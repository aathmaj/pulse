use crate::engine::shader::ShaderCache;
use crate::engine::sharing::TextureShareBridge;
use crate::engine::texture_pool::{PooledTexture, TransientTexturePool};
use crate::nodes::chop::{evaluate_chop_node, ChopData, ChopRuntime};
use crate::nodes::dat::{evaluate_dat_node, DatData, DatRuntime};
use crate::nodes::mat::{evaluate_mat_node, MatData};
use crate::nodes::sop::{evaluate_sop_node, MeshData, MeshRenderer, RaymarchRenderer, SopData};
use crate::nodes::top::{render_top_node, WebcamUploadCache};
use crate::nodes::{NodeData, NodeKind};
use egui_snarl::{NodeId as SnarlNodeId, Snarl};
use petgraph::algo::toposort;
use petgraph::stable_graph::{NodeIndex, StableDiGraph};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy)]
pub struct WireEdge {
    pub from_pin: usize,
    pub to_pin: usize,
}

#[derive(Debug, Clone, Default)]
pub struct CompData {
    pub mesh: MeshData,
    pub instances: Vec<[f32; 4]>,
    pub mat: MatData,
    pub translate: [f32; 3],
    pub rotate_deg: [f32; 3],
    pub scale: [f32; 3],
}

pub struct GraphEngine {
    pub pool: TransientTexturePool,
    pub shaders: ShaderCache,
    pub raymarcher: RaymarchRenderer,
    pub mesh_renderer: MeshRenderer,
    pub chop_rt: ChopRuntime,
    pub dat_rt: DatRuntime,
    pub webcams: WebcamUploadCache,
    pub sharing: TextureShareBridge,

    pub top_outputs: HashMap<u64, PooledTexture>,
    pub chop_outputs: HashMap<u64, ChopData>,
    pub sop_outputs: HashMap<u64, SopData>,
    pub mat_outputs: HashMap<u64, MatData>,
    pub dat_outputs: HashMap<u64, DatData>,
    pub comp_outputs: HashMap<u64, CompData>,
    pub out_texture: Option<PooledTexture>,

    pub dirty_nodes: HashSet<u64>,
    pub last_eval_ms: f32,
    pub last_node_count: usize,
    pub cycle_warning: Option<String>,
}

impl GraphEngine {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let pool = TransientTexturePool::new(device, queue);
        let raymarcher = RaymarchRenderer::new(device, pool.format);
        let mesh_renderer = MeshRenderer::new(device, pool.format);
        Self {
            pool,
            shaders: ShaderCache::new(),
            raymarcher,
            mesh_renderer,
            chop_rt: ChopRuntime::new(),
            dat_rt: DatRuntime::new(),
            webcams: WebcamUploadCache::new(),
            sharing: TextureShareBridge::new(),
            top_outputs: HashMap::new(),
            chop_outputs: HashMap::new(),
            sop_outputs: HashMap::new(),
            mat_outputs: HashMap::new(),
            dat_outputs: HashMap::new(),
            comp_outputs: HashMap::new(),
            out_texture: None,
            dirty_nodes: HashSet::new(),
            last_eval_ms: 0.0,
            last_node_count: 0,
            cycle_warning: None,
        }
    }

    pub fn mark_all_dirty(&mut self, snarl: &Snarl<NodeData>) {
        for (_, node) in snarl.node_ids() {
            self.dirty_nodes.insert(node.id);
        }
    }

    pub fn evaluate(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        snarl: &Snarl<NodeData>,
        time: f32,
        dt: f32,
    ) {
        let t0 = std::time::Instant::now();
        self.pool.begin_frame();
        self.chop_rt.poll_io();
        self.chop_rt.frame_count = self.chop_rt.frame_count.wrapping_add(1);
        self.top_outputs.clear();
        self.out_texture = None;
        self.cycle_warning = None;

        let mut pg = StableDiGraph::<SnarlNodeId, WireEdge>::new();
        let mut snarl_to_pg: HashMap<SnarlNodeId, NodeIndex> = HashMap::new();

        for (sid, _) in snarl.node_ids() {
            let idx = pg.add_node(sid);
            snarl_to_pg.insert(sid, idx);
        }

        let mut incoming_map: HashMap<(u64, usize), (u64, usize)> = HashMap::new();

        for (out_pin, in_pin) in snarl.wires() {
            let from_node = &snarl[out_pin.node];
            let to_node = &snarl[in_pin.node];
            incoming_map.insert((to_node.id, in_pin.input), (from_node.id, out_pin.output));

            if matches!(to_node.kind, NodeKind::Feedback { .. }) {
                continue;
            }

            if let (Some(&a), Some(&b)) = (
                snarl_to_pg.get(&out_pin.node),
                snarl_to_pg.get(&in_pin.node),
            ) {
                pg.add_edge(
                    a,
                    b,
                    WireEdge {
                        from_pin: out_pin.output,
                        to_pin: in_pin.input,
                    },
                );
            }
        }

        let order: Vec<SnarlNodeId> = match toposort(&pg, None) {
            Ok(indices) => indices.into_iter().map(|idx| pg[idx]).collect(),
            Err(_) => {
                self.cycle_warning =
                    Some("Cycle detected! Insert a Feedback TOP to break cycles.".into());
                snarl.node_ids().map(|(sid, _)| sid).collect()
            }
        };

        self.last_node_count = order.len();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Prism Graph Frame"),
        });

        let mut feedback_nodes: Vec<SnarlNodeId> = Vec::new();
        let mut any_sharing = false;

        for sid in &order {
            let node = &snarl[*sid];

            let mut resolved_params: HashMap<String, f32> = HashMap::new();
            for (param_name, binding) in &node.bindings {
                if let Some(chop) = self.chop_outputs.get(&binding.source_node_id) {
                    if let Some((_, val)) = chop.channels.get(binding.channel_index) {
                        resolved_params.insert(
                            param_name.clone(),
                            val * binding.scale + binding.offset,
                        );
                    }
                } else if let Some(dat) = self.dat_outputs.get(&binding.source_node_id) {
                    if let Some((_, val)) = dat.chop_out.channels.get(binding.channel_index) {
                        resolved_params.insert(
                            param_name.clone(),
                            val * binding.scale + binding.offset,
                        );
                    }
                }
            }

            match &node.kind {
                // CHOPs
                NodeKind::ConstantChop { .. }
                | NodeKind::AudioIn { .. }
                | NodeKind::AudioOutChop { .. }
                | NodeKind::Lfo { .. }
                | NodeKind::Math { .. }
                | NodeKind::Lag { .. }
                | NodeKind::TriggerChop { .. }
                | NodeKind::SpeedChop { .. }
                | NodeKind::TrailChop { .. }
                | NodeKind::TimelineChop { .. }
                | NodeKind::MouseChop
                | NodeKind::HandTrackChop { .. }
                | NodeKind::MergeChop
                | NodeKind::ChopNoise { .. }
                | NodeKind::Midi { .. }
                | NodeKind::Osc { .. } => {
                    let in_chop = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(src_id, _)| self.chop_outputs.get(src_id));
                    let in_chop2 = incoming_map
                        .get(&(node.id, 1))
                        .and_then(|(src_id, _)| self.chop_outputs.get(src_id));
                    let out = evaluate_chop_node(
                        &mut self.chop_rt,
                        node.id,
                        &node.kind,
                        node.bypass,
                        time,
                        dt,
                        in_chop,
                        in_chop2,
                        &resolved_params,
                    );
                    self.chop_outputs.insert(node.id, out);
                }

                // DATs
                NodeKind::Table { .. }
                | NodeKind::JsonParser { .. }
                | NodeKind::Text { .. }
                | NodeKind::RhaiScript { .. }
                | NodeKind::ExecuteDat { .. }
                | NodeKind::EvaluateDat { .. } => {
                    let dat_in = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(src_id, _)| self.dat_outputs.get(src_id));
                    let chop_in = incoming_map
                        .get(&(node.id, 1))
                        .and_then(|(src_id, _)| self.chop_outputs.get(src_id));
                    let out = evaluate_dat_node(
                        &mut self.dat_rt,
                        node.id,
                        &node.kind,
                        time,
                        dat_in,
                        chop_in,
                    );
                    self.chop_outputs.insert(node.id, out.chop_out.clone());
                    self.dat_outputs.insert(node.id, out);
                }

                // MATs
                NodeKind::PbrMat { .. } | NodeKind::WireframeMat { .. } => {
                    let map_id = incoming_map.get(&(node.id, 0)).map(|(id, _)| *id);
                    let mat = evaluate_mat_node(&node.kind, map_id, &resolved_params);
                    self.mat_outputs.insert(node.id, mat);
                }

                // COMPs
                NodeKind::GeometryComp {
                    translate,
                    rotate_deg,
                    scale,
                } => {
                    let sop_ref = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(id, _)| self.sop_outputs.get(id));
                    let sop_mesh = sop_ref
                        .map(|s| s.mesh.clone())
                        .unwrap_or_else(|| SopData::default().mesh);
                    let sop_instances = sop_ref
                        .map(|s| s.instances.clone())
                        .unwrap_or_else(|| vec![[0.0; 4]]);
                    let mat = incoming_map
                        .get(&(node.id, 1))
                        .and_then(|(id, _)| self.mat_outputs.get(id))
                        .cloned()
                        .unwrap_or_default();
                    let t = [
                        resolved_params.get("tx").copied().unwrap_or(translate[0]),
                        resolved_params.get("ty").copied().unwrap_or(translate[1]),
                        resolved_params.get("tz").copied().unwrap_or(translate[2]),
                    ];
                    let r = [
                        resolved_params.get("rx").copied().unwrap_or(rotate_deg[0]),
                        resolved_params.get("ry").copied().unwrap_or(rotate_deg[1]),
                        resolved_params.get("rz").copied().unwrap_or(rotate_deg[2]),
                    ];
                    let s = [
                        resolved_params.get("sx").copied().unwrap_or(scale[0]),
                        resolved_params.get("sy").copied().unwrap_or(scale[1]),
                        resolved_params.get("sz").copied().unwrap_or(scale[2]),
                    ];
                    self.comp_outputs.insert(
                        node.id,
                        CompData {
                            mesh: sop_mesh,
                            instances: sop_instances,
                            mat,
                            translate: t,
                            rotate_deg: r,
                            scale: s,
                        },
                    );
                }
                NodeKind::WindowComp { .. } => {
                    if let Some(tex) = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(id, _)| self.top_outputs.get(id))
                    {
                        self.out_texture = Some(tex.clone());
                    }
                }
                NodeKind::BaseComp { .. } => {}

                // SOP / SDF
                NodeKind::GridSop { .. }
                | NodeKind::SphereSop { .. }
                | NodeKind::BoxSop { .. }
                | NodeKind::TorusSop { .. }
                | NodeKind::TransformSop { .. }
                | NodeKind::NoiseSop { .. }
                | NodeKind::MergeSop
                | NodeKind::CopySop { .. }
                | NodeKind::SdfPrimitive { .. }
                | NodeKind::SdfCombine { .. }
                | NodeKind::MeshGen { .. }
                | NodeKind::Camera { .. }
                | NodeKind::Light { .. } => {
                    let in0 = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(src_id, _)| self.sop_outputs.get(src_id));
                    let in1 = incoming_map
                        .get(&(node.id, 1))
                        .and_then(|(src_id, _)| self.sop_outputs.get(src_id));
                    let out = evaluate_sop_node(&node.kind, time, in0, in1, &resolved_params);
                    self.sop_outputs.insert(node.id, out);
                }

                NodeKind::RaymarchRender {
                    max_steps,
                    ambient,
                    glow,
                } => {
                    let default_scene = SopData::default();
                    let scene = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(src_id, _)| self.sop_outputs.get(src_id))
                        .unwrap_or(&default_scene);
                    let cam = incoming_map
                        .get(&(node.id, 1))
                        .and_then(|(src_id, _)| self.sop_outputs.get(src_id));
                    let light = incoming_map
                        .get(&(node.id, 2))
                        .and_then(|(src_id, _)| self.sop_outputs.get(src_id));
                    let amb = resolved_params.get("ambient").copied().unwrap_or(*ambient);
                    let gl = resolved_params.get("glow").copied().unwrap_or(*glow);
                    let tex = self.raymarcher.render(
                        device,
                        queue,
                        &mut encoder,
                        &mut self.pool,
                        node.resolution,
                        time,
                        scene,
                        cam,
                        light,
                        *max_steps,
                        amb,
                        gl,
                    );
                    self.top_outputs.insert(node.id, tex);
                }

                NodeKind::RenderTop { ambient, exposure } => {
                    let default_comp = CompData {
                        mesh: SopData::default().mesh,
                        instances: vec![[0.0; 4]],
                        mat: MatData::default(),
                        translate: [0.0, 0.0, 0.0],
                        rotate_deg: [0.0, time * 25.0, 0.0],
                        scale: [1.0, 1.0, 1.0],
                    };
                    let comp = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(id, _)| self.comp_outputs.get(id))
                        .unwrap_or(&default_comp);
                    let cam = incoming_map
                        .get(&(node.id, 1))
                        .and_then(|(id, _)| self.sop_outputs.get(id));
                    let light = incoming_map
                        .get(&(node.id, 2))
                        .and_then(|(id, _)| self.sop_outputs.get(id));
                    let color_map = comp
                        .mat
                        .color_map_node_id
                        .and_then(|cid| self.top_outputs.get(&cid));
                    let amb = resolved_params.get("ambient").copied().unwrap_or(*ambient);
                    let exp = resolved_params.get("exposure").copied().unwrap_or(*exposure);
                    let tex = self.mesh_renderer.render(
                        device,
                        queue,
                        &mut encoder,
                        &mut self.pool,
                        node.resolution,
                        &comp.mesh,
                        &comp.instances,
                        (comp.translate, comp.rotate_deg, comp.scale),
                        &comp.mat,
                        color_map,
                        cam,
                        light,
                        amb,
                        exp,
                    );
                    self.top_outputs.insert(node.id, tex);
                }

                // Feedback: expose previous frame's texture now; render update at end of frame
                NodeKind::Feedback { .. } => {
                    let (prev_tex, _) = self.pool.feedback_pair(
                        device,
                        node.id,
                        node.resolution[0],
                        node.resolution[1],
                    );
                    self.top_outputs.insert(node.id, prev_tex);
                    feedback_nodes.push(*sid);
                }

                // Standard TOPs
                _ => {
                    let in0 = incoming_map
                        .get(&(node.id, 0))
                        .and_then(|(src_id, _)| self.top_outputs.get(src_id))
                        .cloned();
                    let in1 = incoming_map
                        .get(&(node.id, 1))
                        .and_then(|(src_id, _)| self.top_outputs.get(src_id))
                        .cloned();
                    let tex = render_top_node(
                        device,
                        queue,
                        &mut encoder,
                        &mut self.pool,
                        &mut self.shaders,
                        &mut self.webcams,
                        node.id,
                        &node.kind,
                        node.bypass,
                        node.resolution,
                        time,
                        dt,
                        in0.as_ref(),
                        in1.as_ref(),
                        &resolved_params,
                    );
                    if let NodeKind::Out {
                        share_spout_ndi, ..
                    } = &node.kind
                    {
                        self.out_texture = Some(tex.clone());
                        if *share_spout_ndi {
                            any_sharing = true;
                        }
                    }
                    self.top_outputs.insert(node.id, tex);
                }
            }
        }

        for sid in feedback_nodes {
            let node = &snarl[sid];
            let in0 = incoming_map
                .get(&(node.id, 0))
                .and_then(|(src_id, _)| self.top_outputs.get(src_id))
                .cloned();
            let mut resolved_params = HashMap::new();
            for (param_name, binding) in &node.bindings {
                if let Some(chop) = self.chop_outputs.get(&binding.source_node_id) {
                    if let Some((_, val)) = chop.channels.get(binding.channel_index) {
                        resolved_params.insert(
                            param_name.clone(),
                            val * binding.scale + binding.offset,
                        );
                    }
                }
            }
            let tex = render_top_node(
                device,
                queue,
                &mut encoder,
                &mut self.pool,
                &mut self.shaders,
                &mut self.webcams,
                node.id,
                &node.kind,
                node.bypass,
                node.resolution,
                time,
                dt,
                in0.as_ref(),
                None,
                &resolved_params,
            );
            self.top_outputs.insert(node.id, tex);
        }

        queue.submit(std::iter::once(encoder.finish()));

        self.sharing.active = any_sharing;
        if let Some(ref out_tex) = self.out_texture {
            self.sharing
                .publish_frame_beacon(out_tex.width, out_tex.height, time);
        }

        self.dirty_nodes.clear();
        self.last_eval_ms = t0.elapsed().as_secs_f32() * 1000.0;
    }
}
