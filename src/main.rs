use clap::Parser;
use eframe::egui_wgpu;
use egui::{Color32, ViewportBuilder, ViewportId};
use egui_snarl::ui::{SnarlStyle, SnarlWidget};
use egui_snarl::{NodeId, Snarl};
use prism_studio::engine::graph::GraphEngine;
use prism_studio::engine::project::{build_preset, PresetKind, ProjectFile};
use prism_studio::nodes::{NodeData, NodeKind};
use prism_studio::ui::canvas::PrismSnarlViewer;
use prism_studio::ui::inspector::show_inspector;
use prism_studio::ui::preview::TexturePreviewCallback;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser, Debug)]
#[command(name = "prism-studio", about = "GPU-accelerated real-time visual synthesis studio")]
struct Cli {
    /// Run in standalone player mode without editor UI
    #[arg(long)]
    play: Option<PathBuf>,

    /// Start in borderless fullscreen mode (for standalone player)
    #[arg(long)]
    fullscreen: bool,
}

struct PrismApp {
    snarl: Snarl<NodeData>,
    next_node_id: u64,
    selected_node: Option<NodeId>,
    engine: GraphEngine,
    target_format: wgpu::TextureFormat,
    last_frame: Instant,
    paused: bool,
    sim_time: f32,
    fps_smooth: f32,
    standalone_player: bool,
    show_out_window: bool,
    status_msg: String,
}

impl PrismApp {
    fn new(cc: &eframe::CreationContext<'_>, project: ProjectFile, standalone_player: bool) -> Self {
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .expect("Prism Studio requires the eframe wgpu backend");
        let engine = GraphEngine::new(&render_state.device, &render_state.queue);
        let target_format = render_state.target_format;

        Self {
            snarl: project.snarl,
            next_node_id: project.next_node_id,
            selected_node: None,
            engine,
            target_format,
            last_frame: Instant::now(),
            paused: false,
            sim_time: 0.0,
            fps_smooth: 120.0,
            standalone_player,
            show_out_window: false,
            status_msg: "Ready".to_string(),
        }
    }

    fn load_project(&mut self, project: ProjectFile) {
        self.snarl = project.snarl;
        self.next_node_id = project.next_node_id;
        self.selected_node = None;
        self.engine.mark_all_dirty(&self.snarl);
    }
}

impl eframe::App for PrismApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.0001, 0.1);
        self.last_frame = now;
        let inst_fps = 1.0 / dt;
        self.fps_smooth = self.fps_smooth * 0.92 + inst_fps * 0.08;

        if !self.paused {
            self.sim_time += dt;
        }

        if let Some(render_state) = frame.wgpu_render_state() {
            self.engine.evaluate(
                &render_state.device,
                &render_state.queue,
                &self.snarl,
                self.sim_time,
                dt,
            );
        }

        // Check if any Out TOP requests borderless second-monitor output
        let mut out_requests_fullscreen = false;
        for (_, node) in self.snarl.node_ids() {
            if let NodeKind::Out {
                fullscreen_monitor: true,
                ..
            } = node.kind
            {
                out_requests_fullscreen = true;
            }
        }

        if (self.show_out_window || out_requests_fullscreen) && !self.standalone_player {
            let out_tex = self.engine.out_texture.clone();
            let fmt = self.target_format;
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("prism_out_monitor"),
                ViewportBuilder::default()
                    .with_title("Prism Out Monitor")
                    .with_decorations(false)
                    .with_inner_size([1280.0, 720.0]),
                |vp_ui, _class| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(Color32::BLACK))
                        .show(vp_ui, |ui| {
                            let rect = ui.available_rect_before_wrap();
                            if let Some(ref tex) = out_tex {
                                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                                    rect,
                                    TexturePreviewCallback::from_pooled(u64::MAX - 1, tex, fmt),
                                ));
                            }
                        });
                },
            );
        }

        if self.standalone_player {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(Color32::BLACK))
                .show(ui, |ui| {
                    let rect = ui.available_rect_before_wrap();
                    if let Some(ref tex) = self.engine.out_texture {
                        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                            rect,
                            TexturePreviewCallback::from_pooled(
                                u64::MAX,
                                tex,
                                self.target_format,
                            ),
                        ));
                    } else {
                        ui.centered_and_justified(|ui| {
                            ui.colored_label(Color32::GRAY, "No Out TOP in patch");
                        });
                    }
                });
            ctx.request_repaint();
            return;
        }

        // Top Bar
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("PRISM STUDIO");
                ui.separator();

                ui.menu_button("File", |ui| {
                    if ui.button("Open Patch (.json)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Prism Patch", &["json"])
                            .pick_file()
                        {
                            match ProjectFile::load_from_path(&path) {
                                Ok(proj) => {
                                    self.load_project(proj);
                                    self.status_msg = format!("Loaded {}", path.display());
                                }
                                Err(e) => self.status_msg = format!("Load error: {e}"),
                            }
                        }
                        ui.close();
                    }
                    if ui.button("Save Patch (.json)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Prism Patch", &["json"])
                            .set_file_name("patch.json")
                            .save_file()
                        {
                            let proj = ProjectFile {
                                version: "0.1.0".into(),
                                next_node_id: self.next_node_id,
                                snarl: self.snarl.clone(),
                            };
                            match proj.save_to_path(&path) {
                                Ok(()) => self.status_msg = format!("Saved {}", path.display()),
                                Err(e) => self.status_msg = format!("Save error: {e}"),
                            }
                        }
                        ui.close();
                    }
                });

                ui.menu_button("Presets", |ui| {
                    for preset in [
                        PresetKind::FeedbackFluid,
                        PresetKind::Raymarch3D,
                        PresetKind::CustomWgslRhai,
                    ] {
                        if ui.button(preset.name()).clicked() {
                            self.load_project(build_preset(preset));
                            self.status_msg = "Loaded preset".into();
                            ui.close();
                        }
                    }
                });

                ui.separator();
                if ui.button(if self.paused { "▶ Play" } else { "⏸ Pause" }).clicked() {
                    self.paused = !self.paused;
                }
                ui.toggle_value(&mut self.show_out_window, "🖥 Out Window");

                ui.separator();
                ui.label(format!(
                    "FPS: {:.0} | Graph: {:.2} ms ({} nodes) | Pool: {} tex ({} hits)",
                    self.fps_smooth,
                    self.engine.last_eval_ms,
                    self.engine.last_node_count,
                    self.engine.pool.active_texture_count(),
                    self.engine.pool.pool_hits,
                ));

                if let Some(ref warn) = self.engine.cycle_warning {
                    ui.colored_label(Color32::from_rgb(251, 191, 36), warn);
                } else {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(&self.status_msg);
                    });
                }
            });
        });

        // Right Inspector + Out Monitor Panel
        egui::Panel::right("inspector_panel")
            .default_size(340.0)
            .show(ui, |ui| {
                ui.heading("Output Monitor");
                let avail_w = ui.available_width().max(120.0);
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(avail_w, avail_w * 9.0 / 16.0),
                    egui::Sense::hover(),
                );
                if let Some(ref tex) = self.engine.out_texture {
                    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                        rect,
                        TexturePreviewCallback::from_pooled(u64::MAX, tex, self.target_format),
                    ));
                } else {
                    ui.painter().rect_filled(rect, 4.0, Color32::from_gray(18));
                }

                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(sid) = self.selected_node {
                        if let Some(node) = self.snarl.get_node_mut(sid) {
                            show_inspector(ui, node, &self.engine);
                        } else {
                            self.selected_node = None;
                        }
                    } else {
                        ui.weak("Click a node or right-click the canvas to add operators.");
                    }
                });
            });

        // Central Infinite Zoom/Pan Node Graph
        egui::CentralPanel::default().show(ui, |ui| {
            let mut viewer = PrismSnarlViewer {
                engine: &self.engine,
                target_format: self.target_format,
                selected_node: &mut self.selected_node,
                next_node_id: &mut self.next_node_id,
            };
            let snarl_id = ui.make_persistent_id("prism_snarl_canvas");
            SnarlWidget::new()
                .id(snarl_id)
                .style(SnarlStyle::new())
                .show(&mut self.snarl, &mut viewer, ui);
        });

        ctx.request_repaint();
    }
}

fn main() -> eframe::Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    let (project, standalone) = if let Some(ref path) = cli.play {
        let proj = ProjectFile::load_from_path(path).unwrap_or_else(|e| {
            eprintln!("Failed to load {}: {e}", path.display());
            build_preset(PresetKind::FeedbackFluid)
        });
        (proj, true)
    } else {
        (build_preset(PresetKind::FeedbackFluid), false)
    };

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1560.0, 920.0])
            .with_title(if standalone {
                "Prism Player"
            } else {
                "Prism Studio — Real-Time Visual Synthesis"
            })
            .with_fullscreen(standalone && cli.fullscreen),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "Prism Studio",
        options,
        Box::new(move |cc| Ok(Box::new(PrismApp::new(cc, project, standalone)))),
    )
}
