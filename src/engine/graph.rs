use crate::engine::shader::ShaderCache;
use crate::engine::sharing::TextureShareBridge;
use crate::engine::texture_pool::{PooledTexture, TransientTexturePool};
use crate::nodes::chop::{evaluate_chop_node, ChopData, ChopRuntime};
use crate::nodes::dat::{evaluate_dat_node, DatData, DatRuntime};
use crate::nodes::mat::{evaluate_mat_node, MatData};
use crate::nodes::sop::{evaluate_sop_node, MeshData, MeshRenderer, RaymarchRenderer, SopData};
use crate::nodes::top::particles_flow::ParticleSimRenderer;
use crate::nodes::top::{render_top_node, WebcamUploadCache};
use crate::nodes::{base_comp_input_ports, base_comp_output_ports, NodeData, NodeKind, PinFamily};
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

#[derive(Default)]
struct ParentPortInputs {
    top: HashMap<u64, PooledTexture>,
    chop: HashMap<u64, ChopData>,
    sop: HashMap<u64, SopData>,
}

#[derive(Default)]
struct SubnetworkOutputs {
    top: HashMap<u64, PooledTexture>,
    chop: HashMap<u64, ChopData>,
    sop: HashMap<u64, SopData>,
}

pub struct GraphEngine {
    pub pool: TransientTexturePool,
    pub shaders: ShaderCache,
    pub raymarcher: RaymarchRenderer,
    pub mesh_renderer: MeshRenderer,
    pub particle_sim: ParticleSimRenderer,
    pub chop_rt: ChopRuntime,
    pub dat_rt: DatRuntime,
    pub webcams: WebcamUploadCache,
    pub sharing: TextureShareBridge,

    pub top_outputs: HashMap<u64, PooledTexture>,
    pub chop_outputs: HashMap<u64, ChopData>,
    pub sop_outputs: HashMap<u64, SopData>,
    pub multi_top_outputs: HashMap<(u64, usize), PooledTexture>,
    pub multi_chop_outputs: HashMap<(u64, usize), ChopData>,
    pub multi_sop_outputs: HashMap<(u64, usize), SopData>,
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
        let particle_sim = ParticleSimRenderer::new(device, pool.format);
        Self {
            pool,
            shaders: ShaderCache::new(),
            raymarcher,
            mesh_renderer,
            particle_sim,
            chop_rt: ChopRuntime::new(),
            dat_rt: DatRuntime::new(),
            webcams: WebcamUploadCache::new(),
            sharing: TextureShareBridge::new(),
            top_outputs: HashMap::new(),
            chop_outputs: HashMap::new(),
            sop_outputs: HashMap::new(),
            multi_top_outputs: HashMap::new(),
            multi_chop_outputs: HashMap::new(),
            multi_sop_outputs: HashMap::new(),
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

    fn get_top_input(
        &self,
        incoming_map: &HashMap<(u64, usize), (u64, usize)>,
        node_id: u64,
        pin_idx: usize,
    ) -> Option<PooledTexture> {
        let (src_id, src_pin) = incoming_map.get(&(node_id, pin_idx))?;
        self.multi_top_outputs
            .get(&(*src_id, *src_pin))
            .or_else(|| self.top_outputs.get(src_id))
            .cloned()
    }

    fn get_chop_input(
        &self,
        incoming_map: &HashMap<(u64, usize), (u64, usize)>,
        node_id: u64,
        pin_idx: usize,
    ) -> Option<ChopData> {
        let (src_id, src_pin) = incoming_map.get(&(node_id, pin_idx))?;
        self.multi_chop_outputs
            .get(&(*src_id, *src_pin))
            .or_else(|| self.chop_outputs.get(src_id))
            .cloned()
    }

    fn get_sop_input(
        &self,
        incoming_map: &HashMap<(u64, usize), (u64, usize)>,
        node_id: u64,
        pin_idx: usize,
    ) -> Option<SopData> {
        let (src_id, src_pin) = incoming_map.get(&(node_id, pin_idx))?;
        self.multi_sop_outputs
            .get(&(*src_id, *src_pin))
            .or_else(|| self.sop_outputs.get(src_id))
            .cloned()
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
        self.multi_top_outputs.clear();
        self.multi_chop_outputs.clear();
        self.multi_sop_outputs.clear();
        self.out_texture = None;
        self.cycle_warning = None;
        self.last_node_count = 0;

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Pulse Graph Frame"),
        });

        let mut any_sharing = false;
        let _ = self.evaluate_snarl(
            device,
            queue,
            &mut encoder,
            snarl,
            time,
            dt,
            &ParentPortInputs::default(),
            &mut any_sharing,
            0,
        );

        queue.submit(std::iter::once(encoder.finish()));
        self.webcams.recorders.arm_pending_maps();

        self.sharing.active = any_sharing;
        if let Some(ref out_tex) = self.out_texture {
            self.sharing
                .publish_frame_beacon(out_tex.width, out_tex.height, time);
        }

        self.dirty_nodes.clear();
        self.last_eval_ms = t0.elapsed().as_secs_f32() * 1000.0;
    }

    fn evaluate_snarl(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        snarl: &Snarl<NodeData>,
        time: f32,
        dt: f32,
        parent_inputs: &ParentPortInputs,
        any_sharing: &mut bool,
        depth: usize,
    ) -> SubnetworkOutputs {
        let mut sub_out = SubnetworkOutputs::default();
        if depth > 16 {
            self.cycle_warning = Some("Max BaseComp nesting depth (16) exceeded.".into());
            return sub_out;
        }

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

        self.last_node_count += order.len();
        let mut feedback_nodes: Vec<SnarlNodeId> = Vec::new();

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
                // Sub-Network Port Operators
                NodeKind::InTop { .. } => {
                    let tex = parent_inputs
                        .top
                        .get(&node.id)
                        .cloned()
                        .unwrap_or_else(|| self.pool.fallback_black.clone());
                    self.top_outputs.insert(node.id, tex);
                }
                NodeKind::OutTop { .. } => {
                    let tex = self
                        .get_top_input(&incoming_map, node.id, 0)
                        .unwrap_or_else(|| self.pool.fallback_black.clone());
                    self.top_outputs.insert(node.id, tex.clone());
                    sub_out.top.insert(node.id, tex);
                }
                NodeKind::InChop { .. } => {
                    let chop = parent_inputs.chop.get(&node.id).cloned().unwrap_or_default();
                    self.chop_outputs.insert(node.id, chop);
                }
                NodeKind::OutChop { .. } => {
                    let chop = self
                        .get_chop_input(&incoming_map, node.id, 0)
                        .unwrap_or_default();
                    self.chop_outputs.insert(node.id, chop.clone());
                    sub_out.chop.insert(node.id, chop);
                }
                NodeKind::InSop { .. } => {
                    let sop = parent_inputs.sop.get(&node.id).cloned().unwrap_or_default();
                    self.sop_outputs.insert(node.id, sop);
                }
                NodeKind::OutSop { .. } => {
                    let sop = self
                        .get_sop_input(&incoming_map, node.id, 0)
                        .unwrap_or_default();
                    self.sop_outputs.insert(node.id, sop.clone());
                    sub_out.sop.insert(node.id, sop);
                }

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
                    let in_chop = self.get_chop_input(&incoming_map, node.id, 0);
                    let in_chop2 = self.get_chop_input(&incoming_map, node.id, 1);
                    let out = evaluate_chop_node(
                        &mut self.chop_rt,
                        node.id,
                        &node.kind,
                        node.bypass,
                        time,
                        dt,
                        in_chop.as_ref(),
                        in_chop2.as_ref(),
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
                    let chop_in = self.get_chop_input(&incoming_map, node.id, 1);
                    let out = evaluate_dat_node(
                        &mut self.dat_rt,
                        node.id,
                        &node.kind,
                        time,
                        dat_in,
                        chop_in.as_ref(),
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
                    let sop_ref = self.get_sop_input(&incoming_map, node.id, 0);
                    let sop_mesh = sop_ref
                        .as_ref()
                        .map(|s| s.mesh.clone())
                        .unwrap_or_else(|| SopData::default().mesh);
                    let sop_instances = sop_ref
                        .as_ref()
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
                    if let Some(tex) = self.get_top_input(&incoming_map, node.id, 0) {
                        self.out_texture = Some(tex);
                    }
                }
                NodeKind::BaseComp { subnetwork, .. } => {
                    let in_ports = base_comp_input_ports(subnetwork);
                    let mut p_in = ParentPortInputs::default();
                    for (pin_idx, (port_uid, _, spec)) in in_ports.iter().enumerate() {
                        match spec.family {
                            PinFamily::Top => {
                                if let Some(tex) = self.get_top_input(&incoming_map, node.id, pin_idx) {
                                    p_in.top.insert(*port_uid, tex);
                                }
                            }
                            PinFamily::Chop => {
                                if let Some(chop) = self.get_chop_input(&incoming_map, node.id, pin_idx) {
                                    p_in.chop.insert(*port_uid, chop);
                                }
                            }
                            PinFamily::Sop => {
                                if let Some(sop) = self.get_sop_input(&incoming_map, node.id, pin_idx) {
                                    p_in.sop.insert(*port_uid, sop);
                                }
                            }
                            _ => {}
                        }
                    }

                    let child_out = self.evaluate_snarl(
                        device,
                        queue,
                        encoder,
                        subnetwork,
                        time,
                        dt,
                        &p_in,
                        any_sharing,
                        depth + 1,
                    );

                    let out_ports = base_comp_output_ports(subnetwork);
                    let mut first_top_set = false;
                    for (pin_idx, (port_uid, _, spec)) in out_ports.iter().enumerate() {
                        match spec.family {
                            PinFamily::Top => {
                                if let Some(tex) = child_out.top.get(port_uid) {
                                    self.multi_top_outputs.insert((node.id, pin_idx), tex.clone());
                                    if !first_top_set {
                                        self.top_outputs.insert(node.id, tex.clone());
                                        first_top_set = true;
                                    }
                                }
                            }
                            PinFamily::Chop => {
                                if let Some(chop) = child_out.chop.get(port_uid) {
                                    self.multi_chop_outputs.insert((node.id, pin_idx), chop.clone());
                                    if pin_idx == 0 {
                                        self.chop_outputs.insert(node.id, chop.clone());
                                    }
                                }
                            }
                            PinFamily::Sop => {
                                if let Some(sop) = child_out.sop.get(port_uid) {
                                    self.multi_sop_outputs.insert((node.id, pin_idx), sop.clone());
                                    if pin_idx == 0 {
                                        self.sop_outputs.insert(node.id, sop.clone());
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }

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
                    let in0 = self.get_sop_input(&incoming_map, node.id, 0);
                    let in1 = self.get_sop_input(&incoming_map, node.id, 1);
                    let out = evaluate_sop_node(
                        &node.kind,
                        time,
                        in0.as_ref(),
                        in1.as_ref(),
                        &resolved_params,
                    );
                    self.sop_outputs.insert(node.id, out);
                }

                NodeKind::RaymarchRender {
                    max_steps,
                    ambient,
                    glow,
                } => {
                    let default_scene = SopData::default();
                    let scene_opt = self.get_sop_input(&incoming_map, node.id, 0);
                    let scene = scene_opt.as_ref().unwrap_or(&default_scene);
                    let cam = self.get_sop_input(&incoming_map, node.id, 1);
                    let light = self.get_sop_input(&incoming_map, node.id, 2);
                    let amb = resolved_params.get("ambient").copied().unwrap_or(*ambient);
                    let gl = resolved_params.get("glow").copied().unwrap_or(*glow);
                    let tex = self.raymarcher.render(
                        device,
                        queue,
                        encoder,
                        &mut self.pool,
                        node.resolution,
                        time,
                        scene,
                        cam.as_ref(),
                        light.as_ref(),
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
                    let cam = self.get_sop_input(&incoming_map, node.id, 1);
                    let light = self.get_sop_input(&incoming_map, node.id, 2);
                    let color_map = comp
                        .mat
                        .color_map_node_id
                        .and_then(|cid| self.top_outputs.get(&cid));
                    let amb = resolved_params.get("ambient").copied().unwrap_or(*ambient);
                    let exp = resolved_params.get("exposure").copied().unwrap_or(*exposure);
                    let tex = self.mesh_renderer.render(
                        device,
                        queue,
                        encoder,
                        &mut self.pool,
                        node.resolution,
                        &comp.mesh,
                        &comp.instances,
                        (comp.translate, comp.rotate_deg, comp.scale),
                        &comp.mat,
                        color_map,
                        cam.as_ref(),
                        light.as_ref(),
                        amb,
                        exp,
                    );
                    self.top_outputs.insert(node.id, tex);
                }

                NodeKind::ParticleSim {
                    count,
                    turbulence,
                    damping,
                    attractor_strength,
                    attractor_pos,
                    energy,
                    point_size,
                } => {
                    let flow = self.get_top_input(&incoming_map, node.id, 0);
                    let turb = resolved_params.get("turbulence").copied().unwrap_or(*turbulence);
                    let damp = resolved_params.get("damping").copied().unwrap_or(*damping);
                    let astr = resolved_params
                        .get("attractor_strength")
                        .copied()
                        .unwrap_or(*attractor_strength);
                    let ax = resolved_params.get("ax").copied().unwrap_or(attractor_pos[0]);
                    let ay = resolved_params.get("ay").copied().unwrap_or(attractor_pos[1]);
                    let en = resolved_params.get("energy").copied().unwrap_or(*energy);
                    let ps = resolved_params.get("point_size").copied().unwrap_or(*point_size);
                    let tex = self.particle_sim.render(
                        device,
                        queue,
                        encoder,
                        &mut self.pool,
                        node.id,
                        node.resolution,
                        time,
                        dt,
                        *count,
                        turb,
                        damp,
                        astr,
                        [ax, ay],
                        en,
                        ps,
                        flow.as_ref(),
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
                    let in0 = self.get_top_input(&incoming_map, node.id, 0);
                    let in1 = self.get_top_input(&incoming_map, node.id, 1);
                    let tex = render_top_node(
                        device,
                        queue,
                        encoder,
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
                            *any_sharing = true;
                        }
                    }
                    self.top_outputs.insert(node.id, tex);
                }
            }
        }

        for sid in feedback_nodes {
            let node = &snarl[sid];
            let in0 = self.get_top_input(&incoming_map, node.id, 0);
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
                encoder,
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

        sub_out
    }
}
