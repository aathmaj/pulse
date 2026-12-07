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
}

impl<'a> PrismSnarlViewer<'a> {
    fn spawn_node(&mut self, snarl: &mut Snarl<NodeData>, pos: Pos2, kind: NodeKind) {
        let id = *self.next_node_id;
        *self.next_node_id += 1;
        let sid = snarl.insert_node(pos, NodeData::new(id, kind));
        *self.selected_node = Some(sid);
    }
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
        ui.label(spec.name);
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
        ui.label(spec.name);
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

        // Inline TOP / Raymarch live GPU preview
        if let Some(tex) = self.engine.top_outputs.get(&uid) {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(160.0, 90.0), egui::Sense::click());
            if resp.clicked() {
                *self.selected_node = Some(node_id);
            }
            ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                rect,
                TexturePreviewCallback::from_pooled(uid, tex, self.target_format),
            ));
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
                        ui.colored_label(Color32::from_rgb(56, 189, 248), format!("{ch_name}: {val:.3}"));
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
        ui.label("Add Operator");
        ui.separator();

        ui.menu_button("TOP (Texture)", |ui| {
            let items: Vec<(&str, NodeKind)> = vec![
                ("Noise", NodeKind::Noise { scale: 4.0, speed: 0.4, octaves: 4, seed: 1.0, monochrome: false }),
                ("Ramp", NodeKind::Ramp { angle: 0.0, phase: 0.0, color_a: [0.1, 0.2, 0.8, 1.0], color_b: [0.9, 0.3, 0.5, 1.0] }),
                ("Transform", NodeKind::Transform { translate: [0.0, 0.0], rotate_deg: 0.0, scale: [1.0, 1.0] }),
                ("Composite", NodeKind::Composite { mode: BlendMode::Over, opacity: 1.0 }),
                ("Displace", NodeKind::Displace { strength: [0.05, 0.05], midpoint: 0.5 }),
                ("Level", NodeKind::Level { brightness: 0.0, contrast: 1.0, gamma: 1.0, saturation: 1.0 }),
                ("Blur", NodeKind::Blur { radius: 2.0, passes: 1 }),
                ("Edge", NodeKind::Edge { strength: 1.5, threshold: 0.05 }),
                ("Feedback", NodeKind::Feedback { decay: 0.92, reset: false }),
                ("Webcam In", NodeKind::Webcam { device_index: 0, active: true }),
                ("Custom WGSL Shader", NodeKind::CustomShader { wgsl_code: NodeKind::default_custom_wgsl() }),
                ("Out", NodeKind::Out { fullscreen_monitor: false, share_spout_ndi: false }),
            ];
            for (label, kind) in items {
                if ui.button(label).clicked() {
                    self.spawn_node(snarl, pos, kind);
                    ui.close();
                }
            }
        });

        ui.menu_button("CHOP (Channel)", |ui| {
            let items: Vec<(&str, NodeKind)> = vec![
                ("Audio In (FFT + Beat)", NodeKind::AudioIn { gain: 2.0, beat_threshold: 1.3, smoothing: 0.5 }),
                ("LFO", NodeKind::Lfo { waveform: LfoWaveform::Sine, frequency: 1.0, amplitude: 1.0, offset: 0.0, phase: 0.0 }),
                ("Math", NodeKind::Math { op: MathOp::Multiply, value: 1.0, in_min: 0.0, in_max: 1.0, out_min: 0.0, out_max: 1.0 }),
                ("Lag / Filter", NodeKind::Lag { attack: 0.1, release: 0.25 }),
                ("Noise", NodeKind::ChopNoise { frequency: 1.0, amplitude: 1.0, seed: 1.0 }),
                ("MIDI In", NodeKind::Midi { channel_filter: 0, cc_number: 1 }),
                ("OSC In", NodeKind::Osc { port: 9000, address: "/prism/val".into() }),
            ];
            for (label, kind) in items {
                if ui.button(label).clicked() {
                    self.spawn_node(snarl, pos, kind);
                    ui.close();
                }
            }
        });

        ui.menu_button("SOP / SDF (3D)", |ui| {
            let items: Vec<(&str, NodeKind)> = vec![
                ("SDF Primitive", NodeKind::SdfPrimitive { shape: SdfShape::Sphere, position: [0.0, 0.0, 0.0], size: [0.7, 0.7, 0.7], color: [0.3, 0.85, 1.0] }),
                ("SDF Combine", NodeKind::SdfCombine { op: SdfCombineOp::SmoothUnion, smooth_k: 0.35 }),
                ("Mesh Gen (Instanced)", NodeKind::MeshGen { subdivisions: 16, radius: 1.1, twist: 2.0, instance_count: 8 }),
                ("Camera", NodeKind::Camera { position: [0.0, 1.4, 3.8], target: [0.0, 0.0, 0.0], fov_deg: 50.0 }),
                ("Light", NodeKind::Light { direction: [0.6, 0.8, 0.5], color: [1.0, 0.96, 0.9], intensity: 1.2 }),
                ("Raymarch Render", NodeKind::RaymarchRender { max_steps: 72, ambient: 0.2, glow: 0.6 }),
            ];
            for (label, kind) in items {
                if ui.button(label).clicked() {
                    self.spawn_node(snarl, pos, kind);
                    ui.close();
                }
            }
        });

        ui.menu_button("DAT (Data & Script)", |ui| {
            let items: Vec<(&str, NodeKind)> = vec![
                ("Table", NodeKind::Table { rows: vec![vec!["key".into(), "val".into()], vec!["speed".into(), "1.0".into()]] }),
                ("JSON Parser", NodeKind::JsonParser { raw_json: "{\"intensity\": 0.75}".into(), query_key: "intensity".into() }),
                ("Text", NodeKind::Text { content: "Hello Prism".into() }),
                ("Rhai Script", NodeKind::RhaiScript { script: "(time * 2.0).sin() * 0.5 + 0.5".into() }),
            ];
            for (label, kind) in items {
                if ui.button(label).clicked() {
                    self.spawn_node(snarl, pos, kind);
                    ui.close();
                }
            }
        });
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
