use crate::engine::graph::GraphEngine;
use crate::nodes::{
    BlendMode, ChopDragPayload, LfoWaveform, MathOp, NodeData, NodeKind, SdfCombineOp, SdfShape,
};
use crate::ui::preview::TexturePreviewCallback;
use egui::{Color32, Pos2, Ui};
use egui_snarl::ui::{PinInfo, SnarlViewer};
use egui_snarl::{InPin, NodeId, OutPin, Snarl};

pub struct PrismSnarlViewer<'a> {
    pub engine: &'a GraphEngine,
    pub target_format: wgpu::TextureFormat,
    pub selected_node: &'a mut Option<NodeId>,
    pub next_node_id: &'a mut u64,
    pub enter_subnetwork: &'a mut Option<NodeId>,
}

impl<'a> PrismSnarlViewer<'a> {
    fn spawn_node(&mut self, snarl: &mut Snarl<NodeData>, pos: Pos2, kind: NodeKind) {
        let id = *self.next_node_id;
        *self.next_node_id += 1;
        let sid = snarl.insert_node(pos, NodeData::new(id, kind));
        *self.selected_node = Some(sid);
    }
}

pub fn all_operator_catalog() -> Vec<(&'static str, Vec<(&'static str, NodeKind)>)> {
    vec![
        (
            "TOP (Texture)",
            vec![
                ("Constant", NodeKind::ConstantTop { color: [0.1, 0.4, 0.9, 1.0] }),
                ("Circle", NodeKind::CircleTop { center: [0.5, 0.5], radius: 0.3, softness: 0.02, fill: [1.0, 1.0, 1.0, 1.0], bg: [0.0, 0.0, 0.0, 1.0] }),
                ("Text", NodeKind::TextTop { text: "PULSE".into(), scale: 4.0, pos: [0.15, 0.4], color: [1.0, 1.0, 1.0, 1.0] }),
                ("Movie / Image File In", NodeKind::MovieFileIn { path: String::new() }),
                ("Movie / Seq Out", NodeKind::MovieFileOut { output_dir: String::new(), recording: false, max_fps: 30 }),
                ("Noise", NodeKind::Noise { scale: 4.0, speed: 0.4, octaves: 4, seed: 1.0, monochrome: false }),
                ("Ramp", NodeKind::Ramp { angle: 0.0, phase: 0.0, color_a: [0.1, 0.2, 0.8, 1.0], color_b: [0.9, 0.3, 0.5, 1.0] }),
                ("Transform", NodeKind::Transform { translate: [0.0, 0.0], rotate_deg: 0.0, scale: [1.0, 1.0] }),
                ("Composite", NodeKind::Composite { mode: BlendMode::Over, opacity: 1.0 }),
                ("Displace", NodeKind::Displace { strength: [0.05, 0.05], midpoint: 0.5 }),
                ("Level", NodeKind::Level { brightness: 0.0, contrast: 1.0, gamma: 1.0, saturation: 1.0 }),
                ("HSV Adjust", NodeKind::HsvAdjust { hue_shift: 0.0, saturation: 1.0, value: 1.0 }),
                ("Chroma Key", NodeKind::ChromaKey { key_color: [0.0, 1.0, 0.0], tolerance: 0.25, softness: 0.1 }),
                ("Lookup LUT", NodeKind::LookupTop { strength: 1.0 }),
                ("Kaleidoscope / Mirror", NodeKind::MirrorTop { segments: 6, angle_deg: 0.0, zoom: 1.0 }),
                ("Blob Track (HUD)", NodeKind::BlobTrack { threshold: 0.42, box_scale: 0.9, bg_mix: 0.85 }),
                ("CRT / Glitch", NodeKind::CrtGlitch { rgb_split: 0.008, glitch: 0.35, scanlines: 0.25, curvature: 0.12 }),
                ("ASCII / Halftone", NodeKind::AsciiHalftone { density: 54.0, contrast: 1.25, monochrome: false }),
                ("Curl Particles", NodeKind::CurlParticles { speed: 1.2, turbulence: 1.4, particle_size: 0.022, energy: 0.5 }),
                ("Feature ID Track", NodeKind::FeatureTrack { threshold: 0.45, density: 22.0, show_lines: true, bg_mix: 0.85 }),
                ("Quad Warp / CornerPin", NodeKind::QuadWarp { tl: [0.32, 0.35], tr: [0.85, 0.25], br: [0.78, 0.62], bl: [0.38, 0.48] }),
                ("Slit-Scan", NodeKind::SlitScan { speed: 2.0, slices: 36.0, stretch: 0.08, rgb_disp: 0.012 }),
                ("Chromatic Fluid", NodeKind::ReactionFluid { swirl: 3.2, dispersion: 0.28, contrast: 2.2, speed: 1.2 }),
                ("Hand Constellation", NodeKind::Constellation { bg_mix: 0.85, spread: 0.14, web_alpha: 0.85, hand_a: [0.58, 0.28], hand_b: [0.42, 0.72] }),
                ("Particle Sim (100k-1M GPU)", NodeKind::ParticleSim { count: 100_000, turbulence: 1.2, damping: 0.96, attractor_strength: 1.4, attractor_pos: [0.5, 0.5], energy: 0.5, point_size: 0.008 }),
                ("Optical Flow (Compute)", NodeKind::OpticalFlow { gain: 8.0, smoothing: 0.02, threshold: 0.005 }),
                ("Blur", NodeKind::Blur { radius: 2.0, passes: 1 }),
                ("Edge", NodeKind::Edge { strength: 1.5, threshold: 0.05 }),
                ("Feedback", NodeKind::Feedback { decay: 0.92, reset: false }),
                ("Cache / Delay", NodeKind::CacheTop { max_frames: 16, delay_frames: 8 }),
                ("Webcam In", NodeKind::Webcam { device_index: 0, active: true }),
                ("Custom WGSL Shader", NodeKind::CustomShader { wgsl_code: NodeKind::default_custom_wgsl() }),
                ("Compute WGSL Shader", NodeKind::ComputeShader { wgsl_code: NodeKind::default_compute_wgsl() }),
                ("Render 3D", NodeKind::RenderTop { ambient: 0.18, exposure: 1.0 }),
                ("Out", NodeKind::Out { fullscreen_monitor: false, share_spout_ndi: false }),
                ("In TOP (Subnetwork Port)", NodeKind::InTop { port_index: 0, label: "in".into() }),
                ("Out Port TOP (Subnetwork)", NodeKind::OutTop { port_index: 0, label: "out".into() }),
            ],
        ),
        (
            "CHOP (Channel)",
            vec![
                ("Constant", NodeKind::ConstantChop { channels: vec![("c0".into(), 1.0), ("c1".into(), 0.5)] }),
                ("Audio In (FFT + Beat)", NodeKind::AudioIn { gain: 2.0, beat_threshold: 1.3, smoothing: 0.5 }),
                ("Audio Out (Synth)", NodeKind::AudioOutChop { enabled: false, base_freq: 220.0, gain: 0.15 }),
                ("LFO", NodeKind::Lfo { waveform: LfoWaveform::Sine, frequency: 1.0, amplitude: 1.0, offset: 0.0, phase: 0.0 }),
                ("Math", NodeKind::Math { op: MathOp::Multiply, value: 1.0, in_min: 0.0, in_max: 1.0, out_min: 0.0, out_max: 1.0 }),
                ("Lag / Filter", NodeKind::Lag { attack: 0.1, release: 0.25 }),
                ("Trigger ADSR", NodeKind::TriggerChop { threshold: 0.5, attack: 0.05, decay: 0.2, sustain: 0.6, release: 0.4, manual_trigger: false }),
                ("Speed (Integrate)", NodeKind::SpeedChop { rate: 1.0, reset: false }),
                ("Trail Scope", NodeKind::TrailChop { length: 96 }),
                ("Timeline", NodeKind::TimelineChop { bpm: 120.0 }),
                ("Mouse", NodeKind::MouseChop),
                ("Hand Track (Dual)", NodeKind::HandTrackChop { animate: true, speed: 1.0 }),
                ("Merge", NodeKind::MergeChop),
                ("Noise", NodeKind::ChopNoise { frequency: 1.0, amplitude: 1.0, seed: 1.0 }),
                ("MIDI In", NodeKind::Midi { channel_filter: 0, cc_number: 1 }),
                ("OSC In", NodeKind::Osc { port: 9000, address: "/pulse/val".into() }),
                ("In CHOP (Subnetwork Port)", NodeKind::InChop { port_index: 0, label: "in".into() }),
                ("Out Port CHOP (Subnetwork)", NodeKind::OutChop { port_index: 0, label: "out".into() }),
            ],
        ),
        (
            "SOP / SDF (3D)",
            vec![
                ("Grid Mesh", NodeKind::GridSop { size: [2.5, 2.5], rows: 16, cols: 16 }),
                ("Sphere Mesh", NodeKind::SphereSop { radius: 0.9, rings: 16, segments: 24 }),
                ("Box Mesh", NodeKind::BoxSop { size: [1.2, 1.2, 1.2] }),
                ("Torus Mesh", NodeKind::TorusSop { major_radius: 0.9, minor_radius: 0.32, rings: 16, segments: 32 }),
                ("Transform SOP", NodeKind::TransformSop { translate: [0.0, 0.0, 0.0], rotate_deg: [0.0, 0.0, 0.0], scale: [1.0, 1.0, 1.0] }),
                ("Noise SOP", NodeKind::NoiseSop { amplitude: 0.2, frequency: 3.0, speed: 1.5 }),
                ("Merge SOP", NodeKind::MergeSop),
                ("Copy / Instance SOP", NodeKind::CopySop { count: 8, radius: 1.5, height_step: 0.0, twist_deg: 25.0 }),
                ("SDF Primitive", NodeKind::SdfPrimitive { shape: SdfShape::Sphere, position: [0.0, 0.0, 0.0], size: [0.7, 0.7, 0.7], color: [0.3, 0.85, 1.0] }),
                ("SDF Combine", NodeKind::SdfCombine { op: SdfCombineOp::SmoothUnion, smooth_k: 0.35 }),
                ("Mesh Gen (Instanced)", NodeKind::MeshGen { subdivisions: 16, radius: 1.1, twist: 2.0, instance_count: 8 }),
                ("Camera", NodeKind::Camera { position: [0.0, 1.4, 3.8], target: [0.0, 0.0, 0.0], fov_deg: 50.0 }),
                ("Light", NodeKind::Light { direction: [0.6, 0.8, 0.5], color: [1.0, 0.96, 0.9], intensity: 1.2 }),
                ("Raymarch Render", NodeKind::RaymarchRender { max_steps: 72, ambient: 0.2, glow: 0.6 }),
                ("In SOP (Subnetwork Port)", NodeKind::InSop { port_index: 0, label: "in".into() }),
                ("Out Port SOP (Subnetwork)", NodeKind::OutSop { port_index: 0, label: "out".into() }),
            ],
        ),
        (
            "MAT (Material)",
            vec![
                ("PBR Material", NodeKind::PbrMat { base_color: [0.25, 0.75, 0.98, 1.0], metallic: 0.6, roughness: 0.25, emissive: [0.0, 0.05, 0.1] }),
                ("Phong Material", NodeKind::WireframeMat { color: [0.95, 0.35, 0.7, 1.0], shininess: 32.0 }),
            ],
        ),
        (
            "DAT (Data & Script)",
            vec![
                ("Table", NodeKind::Table { rows: vec![vec!["key".into(), "val".into()], vec!["speed".into(), "1.0".into()]] }),
                ("JSON Parser", NodeKind::JsonParser { raw_json: "{\"intensity\": 0.75}".into(), query_key: "intensity".into() }),
                ("Text", NodeKind::Text { content: "Hello Pulse".into() }),
                ("Rhai Script", NodeKind::RhaiScript { script: "(time * 2.0).sin() * 0.5 + 0.5".into() }),
                ("Execute DAT", NodeKind::ExecuteDat { script: "(time * 3.0).cos()".into(), on_beat: false }),
                ("Evaluate DAT", NodeKind::EvaluateDat { expression: "text".into() }),
            ],
        ),
        (
            "COMP (Component)",
            vec![
                ("Geometry COMP", NodeKind::GeometryComp { translate: [0.0, 0.0, 0.0], rotate_deg: [0.0, 0.0, 0.0], scale: [1.0, 1.0, 1.0] }),
                ("Window Perform COMP", NodeKind::WindowComp { title: "Perform".into(), borderless: true, perform_mode: false }),
                ("Base COMP", NodeKind::BaseComp { label: "Subnetwork".into(), notes: "Double-click or click Enter to open".into(), subnetwork: Box::new(Snarl::new()) }),
            ],
        ),
    ]
}

impl<'a> SnarlViewer<NodeData> for PrismSnarlViewer<'a> {
    fn title(&mut self, node: &NodeData) -> String {
        let prefix = if node.bypass { "[BYPASS] " } else { "" };
        format!("{prefix}{} ({})", node.name, node.family().label())
    }

    fn header_frame(
        &mut self,
        default: egui::Frame,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        snarl: &Snarl<NodeData>,
    ) -> egui::Frame {
        let data = &snarl[node];
        let mut frame = default.fill(data.family().header_color());
        if *self.selected_node == Some(node) {
            frame = frame.stroke(egui::Stroke::new(2.0, Color32::WHITE));
        }
        frame
    }

    fn inputs(&mut self, node: &NodeData) -> usize {
        node.input_pins().len()
    }

    fn outputs(&mut self, node: &NodeData) -> usize {
        node.output_pins().len()
    }

    fn show_input(
        &mut self,
        pin: &InPin,
        ui: &mut Ui,
        snarl: &mut Snarl<NodeData>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        let node = &snarl[pin.id.node];
        let spec = &node.input_pins()[pin.id.input];
        ui.label(spec.name.as_ref());
        PinInfo::circle().with_fill(spec.family.wire_color())
    }

    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut Ui,
        snarl: &mut Snarl<NodeData>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        let node = &snarl[pin.id.node];
        let spec = &node.output_pins()[pin.id.output];
        ui.label(spec.name.as_ref());
        PinInfo::circle().with_fill(spec.family.wire_color())
    }

    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<NodeData>) {
        let from_fam = snarl[from.id.node].output_pins()[from.id.output].family;
        let to_fam = snarl[to.id.node].input_pins()[to.id.input].family;
        if from_fam == to_fam {
            for &remote in &to.remotes {
                snarl.disconnect(remote, to.id);
            }
            snarl.connect(from.id, to.id);
        }
    }

    fn has_body(&mut self, _node: &NodeData) -> bool {
        true
    }

    fn show_body(
        &mut self,
        node_id: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<NodeData>,
    ) {
        let node = &snarl[node_id];
        let uid = node.id;

        if ui
            .small_button(if *self.selected_node == Some(node_id) {
                "Selected"
            } else {
                "Inspect"
            })
            .clicked()
        {
            *self.selected_node = Some(node_id);
        }

        // Inline TOP / Raymarch / Render3D live GPU preview (16:9)
        if let Some(tex) = self.engine.top_outputs.get(&uid) {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(176.0, 99.0), egui::Sense::click());
            if resp.clicked() {
                *self.selected_node = Some(node_id);
            }
            ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                rect,
                TexturePreviewCallback::from_pooled(uid, tex, self.target_format),
            ));
        }

        // BaseCOMP Sub-Network Dive Button
        if let NodeKind::BaseComp { label, .. } = &node.kind {
            if ui.button(format!("↳ Enter {label}")).clicked() {
                *self.enter_subnetwork = Some(node_id);
            }
        }

        // Inline Trail Scope waveform if TrailChop
        if let Some(trail) = self.engine.chop_rt.trails.get(&uid) {
            if trail.len() >= 2 {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 36.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 3.0, Color32::from_gray(20));
                let pts: Vec<Pos2> = trail
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let x = rect.left() + (i as f32 / (trail.len() - 1) as f32) * rect.width();
                        let norm = (v.clamp(-1.0, 1.0) * 0.5 + 0.5).clamp(0.0, 1.0);
                        let y = rect.bottom() - norm * rect.height();
                        egui::pos2(x, y)
                    })
                    .collect();
                ui.painter().add(egui::Shape::line(
                    pts,
                    egui::Stroke::new(1.5, Color32::from_rgb(56, 189, 248)),
                ));
            }
        }

        // Inline CHOP channels (draggable onto any inspector slider!)
        if let Some(chop) = self.engine.chop_outputs.get(&uid) {
            for (idx, (ch_name, val)) in chop.channels.iter().enumerate() {
                let payload = ChopDragPayload {
                    source_node_id: uid,
                    channel_index: idx,
                    channel_name: ch_name.clone(),
                };
                ui.dnd_drag_source(ui.make_persistent_id(("chop_drag", uid, idx)), payload, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            Color32::from_rgb(56, 189, 248),
                            format!("{ch_name}: {val:.3}"),
                        );
                        let norm = (*val).clamp(-1.0, 1.0) * 0.5 + 0.5;
                        let (bar_rect, _) =
                            ui.allocate_exact_size(egui::vec2(60.0, 10.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(bar_rect, 2.0, Color32::from_gray(30));
                        let mut fill = bar_rect;
                        fill.set_width(bar_rect.width() * norm);
                        ui.painter()
                            .rect_filled(fill, 2.0, Color32::from_rgb(56, 189, 248));
                    });
                });
            }
        }

        // Inline DAT text preview
        if let Some(dat) = self.engine.dat_outputs.get(&uid) {
            let preview: String = dat.text.chars().take(100).collect();
            ui.monospace(preview);
        }

        // Inline shader or Rhai errors
        if let Some(err) = self.engine.shaders.shader_errors.get(&uid) {
            ui.colored_label(
                Color32::from_rgb(248, 113, 113),
                format!("WGSL Error: {}", err.lines().next().unwrap_or(err)),
            );
        }
        if let Some(err) = self.engine.dat_rt.errors.get(&uid) {
            ui.colored_label(Color32::from_rgb(248, 113, 113), err);
        }
    }

    fn has_graph_menu(&mut self, _pos: Pos2, _snarl: &mut Snarl<NodeData>) -> bool {
        true
    }

    fn show_graph_menu(&mut self, pos: Pos2, ui: &mut Ui, snarl: &mut Snarl<NodeData>) {
        ui.label("Add Operator (or press Tab)");
        ui.separator();
        for (cat_name, items) in all_operator_catalog() {
            ui.menu_button(cat_name, |ui| {
                for (label, kind) in items {
                    if ui.button(label).clicked() {
                        self.spawn_node(snarl, pos, kind);
                        ui.close();
                    }
                }
            });
        }
    }

    fn has_node_menu(&mut self, _node: &NodeData) -> bool {
        true
    }

    fn show_node_menu(
        &mut self,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut Ui,
        snarl: &mut Snarl<NodeData>,
    ) {
        if ui.button("Inspect").clicked() {
            *self.selected_node = Some(node);
            ui.close();
        }
        let bypass = &mut snarl[node].bypass;
        if ui.checkbox(bypass, "Bypass").changed() {
            ui.close();
        }
        if ui.button("Delete Node").clicked() {
            if *self.selected_node == Some(node) {
                *self.selected_node = None;
            }
            snarl.remove_node(node);
            ui.close();
        }
    }
}
