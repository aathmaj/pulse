use clap::Parser;
use eframe::egui_wgpu;
use egui::{Color32, CornerRadius, Key, Stroke, ViewportBuilder, ViewportId};
use egui_snarl::ui::{BackgroundPattern, Grid, SnarlStyle, SnarlWidget};
use egui_snarl::{NodeId, Snarl};
use pulse::engine::addons::{
    convert_glsl_to_wgsl, AddonManifest, AddonOpKind, AddonOperatorDef, AddonParamSpec,
    AddonRegistry,
};
use pulse::engine::graph::GraphEngine;
use pulse::engine::project::{
    build_preset, scan_macros_dir, PresetKind, ProjectFile, PulseCompMacro,
};
use pulse::nodes::{NodeData, NodeKind};
use pulse::ui::canvas::{all_operator_catalog, PrismSnarlViewer};
use pulse::ui::inspector::show_inspector;
use pulse::ui::preview::TexturePreviewCallback;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser, Debug)]
#[command(name = "pulse", about = "Pulse — GPU-accelerated real-time visual synthesis studio")]
struct Cli {
    /// Run in standalone player mode without editor UI
    #[arg(long)]
    play: Option<PathBuf>,

    /// Start in borderless fullscreen mode (for standalone player)
    #[arg(long)]
    fullscreen: bool,

    /// Optional starter preset: fluid, raymarch, custom, pbr, compute
    #[arg(long)]
    preset: Option<String>,

    /// Capture a screenshot of the running studio UI after a few frames and exit
    #[arg(long)]
    screenshot: Option<PathBuf>,

    /// Capture an animated looping GIF of the running studio UI and exit
    #[arg(long)]
    capture_gif: Option<PathBuf>,
}

fn apply_pulse_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(17, 20, 28);
    v.window_fill = Color32::from_rgb(20, 24, 34);
    v.extreme_bg_color = Color32::from_rgb(9, 11, 16);
    v.faint_bg_color = Color32::from_rgb(24, 29, 41);
    v.widgets.noninteractive.bg_fill = Color32::from_rgb(22, 26, 36);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(38, 44, 61));
    v.widgets.inactive.bg_fill = Color32::from_rgb(30, 36, 50);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(48, 56, 77));
    v.widgets.hovered.bg_fill = Color32::from_rgb(42, 52, 74);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(56, 189, 248));
    v.widgets.active.bg_fill = Color32::from_rgb(34, 88, 128);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(56, 189, 248, 70);
    v.selection.stroke = Stroke::new(1.5, Color32::from_rgb(56, 189, 248));
    v.window_corner_radius = CornerRadius::same(6);
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(7.0, 5.0);
    ctx.set_style_of(egui::Theme::Dark, style);
}

fn pulse_snarl_style() -> SnarlStyle {
    let mut s = SnarlStyle::new();
    s.bg_pattern = Some(BackgroundPattern::Grid(Grid::new(
        egui::vec2(32.0, 32.0),
        0.0,
    )));
    s.wire_width = Some(2.8);
    s.pin_size = Some(6.5);
    s.node_frame = Some(
        egui::Frame::window(&egui::Style::default())
            .fill(Color32::from_rgb(20, 24, 33))
            .stroke(Stroke::new(1.0, Color32::from_rgb(46, 54, 72)))
            .corner_radius(CornerRadius::same(6)),
    );
    s
}

struct PrismApp {
    snarl: Snarl<NodeData>,
    next_node_id: u64,
    selected_node: Option<NodeId>,
    nav_path: Vec<(NodeId, String)>,
    undo_stack: Vec<Snarl<NodeData>>,
    redo_stack: Vec<Snarl<NodeData>>,
    engine: GraphEngine,
    target_format: wgpu::TextureFormat,
    last_frame: Instant,
    paused: bool,
    sim_time: f32,
    bpm: f32,
    fps_smooth: f32,
    standalone_player: bool,
    perform_mode: bool,
    show_out_window: bool,
    show_op_dock: bool,
    show_quick_add: bool,
    show_addons_window: bool,
    quick_add_query: String,
    addon_import_name: String,
    addon_import_glsl: String,
    clipboard_node: Option<NodeData>,
    addons: AddonRegistry,
    macros: Vec<(String, PulseCompMacro)>,
    status_msg: String,
    screenshot_path: Option<PathBuf>,
    screenshot_requested: bool,
    screenshot_done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    gif_path: Option<PathBuf>,
    gif_frames: std::sync::Arc<std::sync::Mutex<Vec<image::Frame>>>,
    gif_in_flight: std::sync::Arc<std::sync::atomic::AtomicBool>,
    frame_counter: u32,
}

impl PrismApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        project: ProjectFile,
        standalone_player: bool,
        screenshot_path: Option<PathBuf>,
        gif_path: Option<PathBuf>,
    ) -> Self {
        apply_pulse_theme(&cc.egui_ctx);
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .expect("Pulse requires the eframe wgpu backend");
        let engine = GraphEngine::new(&render_state.device, &render_state.queue);
        let target_format = render_state.target_format;

        Self {
            snarl: project.snarl,
            next_node_id: project.next_node_id,
            selected_node: None,
            nav_path: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            engine,
            target_format,
            last_frame: Instant::now(),
            paused: false,
            sim_time: 0.0,
            bpm: 120.0,
            fps_smooth: 120.0,
            standalone_player,
            perform_mode: false,
            show_out_window: false,
            show_op_dock: true,
            show_quick_add: false,
            show_addons_window: false,
            quick_add_query: String::new(),
            addon_import_name: "My Custom Effect".to_string(),
            addon_import_glsl: "vec3 col = 0.5 + 0.5 * cos(iTime + uv.xyx + vec3(0.0, 2.0, 4.0));\nreturn vec4<f32>(col, 1.0);".to_string(),
            clipboard_node: None,
            addons: AddonRegistry::new(),
            macros: scan_macros_dir(std::path::Path::new("macros")),
            status_msg: "Ready · Tab: Quick Add · F1: Perform Mode · Ctrl+Z/Y/C/V".to_string(),
            screenshot_path,
            screenshot_requested: false,
            screenshot_done: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            gif_path,
            gif_frames: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            gif_in_flight: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            frame_counter: 0,
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= 32 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snarl.clone());
        self.redo_stack.clear();
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.snarl.clone());
            self.snarl = prev;
            self.selected_node = None;
            self.status_msg = "Undid last action".into();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.snarl.clone());
            self.snarl = next;
            self.selected_node = None;
            self.status_msg = "Redid action".into();
        }
    }

    fn load_project(&mut self, project: ProjectFile) {
        self.push_undo();
        self.snarl = project.snarl;
        self.next_node_id = project.next_node_id;
        self.selected_node = None;
        self.nav_path.clear();
        self.engine.mark_all_dirty(&self.snarl);
    }
}

fn with_active_snarl<R>(
    cur: &mut Snarl<NodeData>,
    nav_path: &[(NodeId, String)],
    f: impl FnOnce(&mut Snarl<NodeData>) -> R,
) -> R {
    if let Some(((nid, _), rest)) = nav_path.split_first() {
        if let Some(node) = cur.get_node_mut(*nid) {
            if let NodeKind::BaseComp { subnetwork, .. } = &mut node.kind {
                return with_active_snarl(subnetwork, rest, f);
            }
        }
    }
    f(cur)
}

impl eframe::App for PrismApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_counter += 1;

        if let Some(ref out_path) = self.screenshot_path {
            if self.screenshot_done.load(std::sync::atomic::Ordering::Acquire) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if self.frame_counter >= 15 && !self.screenshot_requested {
                self.screenshot_requested = true;
                let path = out_path.clone();
                let done = self.screenshot_done.clone();
                let ctx_c = ctx.clone();
                ctx.request_screenshot(move |color_img| {
                    let w = color_img.width() as u32;
                    let h = color_img.height() as u32;
                    let raw: Vec<u8> = color_img
                        .pixels
                        .iter()
                        .flat_map(|c| c.to_array())
                        .collect();
                    let _ = image::save_buffer(&path, &raw, w, h, image::ColorType::Rgba8);
                    done.store(true, std::sync::atomic::Ordering::Release);
                    ctx_c.request_repaint();
                });
            }
        }

        // Handle automated animated GIF capture & exit
        if let Some(ref gpath) = self.gif_path {
            const TARGET_FRAMES: usize = 20;
            let captured_count = self.gif_frames.lock().map(|v| v.len()).unwrap_or(0);
            if captured_count >= TARGET_FRAMES {
                if let Some(parent) = gpath.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Ok(file) = std::fs::File::create(gpath) {
                    let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(file, 10);
                    let _ = encoder.set_repeat(image::codecs::gif::Repeat::Infinite);
                    if let Ok(mut frames) = self.gif_frames.lock() {
                        let _ = encoder.encode_frames(frames.drain(..));
                    }
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if self.frame_counter >= 8
                && !self.gif_in_flight.load(std::sync::atomic::Ordering::Acquire)
            {
                self.gif_in_flight.store(true, std::sync::atomic::Ordering::Release);
                let frames_arc = self.gif_frames.clone();
                let flight = self.gif_in_flight.clone();
                let ctx_c = ctx.clone();
                ctx.request_screenshot(move |color_img| {
                    let w = color_img.width() as u32;
                    let h = color_img.height() as u32;
                    let raw: Vec<u8> = color_img
                        .pixels
                        .iter()
                        .flat_map(|c| c.to_array())
                        .collect();
                    if let Some(rgba) = image::RgbaImage::from_raw(w, h, raw) {
                        let resized = image::imageops::resize(
                            &rgba,
                            800,
                            476,
                            image::imageops::FilterType::Triangle,
                        );
                        let frame = image::Frame::from_parts(
                            resized,
                            0,
                            0,
                            image::Delay::from_numer_denom_ms(50, 1),
                        );
                        if let Ok(mut guard) = frames_arc.lock() {
                            guard.push(frame);
                        }
                    }
                    flight.store(false, std::sync::atomic::Ordering::Release);
                    ctx_c.request_repaint();
                });
            }
        }

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.0001, 0.1);
        self.last_frame = now;
        let inst_fps = 1.0 / dt;
        self.fps_smooth = self.fps_smooth * 0.92 + inst_fps * 0.08;

        // Global shortcuts
        if ctx.input(|i| i.key_pressed(Key::F1)) && !self.standalone_player {
            self.perform_mode = !self.perform_mode;
        }
        if ctx.input(|i| i.key_pressed(Key::Tab)) && !self.standalone_player && !self.perform_mode {
            self.show_quick_add = !self.show_quick_add;
            self.quick_add_query.clear();
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.show_quick_add = false;
            self.perform_mode = false;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) && !self.standalone_player {
            self.undo();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Y)) && !self.standalone_player {
            self.redo();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::C)) && !self.standalone_player {
            if let Some(sid) = self.selected_node {
                let copied = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                    snarl.get_node(sid).cloned()
                });
                if let Some(n) = copied {
                    self.clipboard_node = Some(n);
                    self.status_msg = "Copied node to clipboard".into();
                }
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::V)) && !self.standalone_player {
            if let Some(mut n) = self.clipboard_node.clone() {
                self.push_undo();
                let id = self.next_node_id;
                self.next_node_id += 1;
                n.id = id;
                let pos = egui::pos2((id as f32 * 35.0) % 360.0, (id as f32 * 25.0) % 240.0);
                let sid = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                    snarl.insert_node(pos, n)
                });
                self.selected_node = Some(sid);
                self.status_msg = "Pasted node".into();
            }
        }

        // Update Mouse CHOP state
        let screen_rect = ctx.content_rect();
        ctx.input(|i| {
            if let Some(pos) = i.pointer.hover_pos() {
                self.engine.chop_rt.mouse_state[0] =
                    ((pos.x - screen_rect.left()) / screen_rect.width().max(1.0)).clamp(0.0, 1.0);
                self.engine.chop_rt.mouse_state[1] =
                    ((pos.y - screen_rect.top()) / screen_rect.height().max(1.0)).clamp(0.0, 1.0);
            }
            self.engine.chop_rt.mouse_state[2] = if i.pointer.primary_down() { 1.0 } else { 0.0 };
            self.engine.chop_rt.mouse_state[3] = if i.pointer.secondary_down() { 1.0 } else { 0.0 };
        });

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

        let mut out_requests_fullscreen = false;
        for (_, node) in self.snarl.node_ids() {
            match &node.kind {
                NodeKind::Out {
                    fullscreen_monitor: true,
                    ..
                } => out_requests_fullscreen = true,
                NodeKind::WindowComp {
                    perform_mode: true, ..
                } => out_requests_fullscreen = true,
                _ => {}
            }
        }

        if (self.show_out_window || out_requests_fullscreen)
            && !self.standalone_player
            && !self.perform_mode
        {
            let out_tex = self.engine.out_texture.clone();
            let fmt = self.target_format;
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("pulse_out_monitor"),
                ViewportBuilder::default()
                    .with_title("Pulse Out Monitor")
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

        if self.standalone_player || self.perform_mode {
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
            // Addons & GLSL->WGSL Converter Window
        if self.show_addons_window {
            let mut open = self.show_addons_window;
            egui::Window::new("🧩 Pulse Addons & Shader Importer")
                .open(&mut open)
                .default_width(480.0)
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(&self.addons.last_status);
                        if ui.button("↻ Reload addons/").clicked() {
                            self.addons.scan_dir(std::path::Path::new("addons"));
                        }
                    });
                    ui.separator();
                    ui.strong("Installed Addons (click operator to spawn):");
                    egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        let addons_snap = self.addons.addons.clone();
                        for addon in addons_snap {
                            ui.group(|ui| {
                                ui.label(format!("{} v{} by {}", addon.name, addon.version, addon.author));
                                ui.horizontal_wrapped(|ui| {
                                    for op in addon.operators {
                                        if ui.button(format!("+ {}", op.label)).clicked() {
                                            self.push_undo();
                                            let id = self.next_node_id;
                                            self.next_node_id += 1;
                                            let kind = match op.kind {
                                                AddonOpKind::TopFragment => NodeKind::AddonTop {
                                                    op_id: op.op_id.clone(),
                                                    label: op.label.clone(),
                                                    wgsl_code: op.code.clone(),
                                                    params: op.params.iter().map(|p| (p.name.clone(), p.default, p.min, p.max)).collect(),
                                                },
                                                AddonOpKind::TopCompute => NodeKind::ComputeShader {
                                                    wgsl_code: op.code.clone(),
                                                },
                                                AddonOpKind::ChopRhai => NodeKind::RhaiScript {
                                                    script: op.code.clone(),
                                                },
                                            };
                                            let pos = egui::pos2((id as f32 * 35.0) % 320.0, (id as f32 * 20.0) % 220.0);
                                            let sid = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                                                snarl.insert_node(pos, NodeData::new(id, kind))
                                            });
                                            self.selected_node = Some(sid);
                                        }
                                    }
                                });
                            });
                        }
                    });

                    ui.separator();
                    ui.strong("Import GLSL / Shadertoy → Convert to Pulse WGSL Addon:");
                    ui.horizontal(|ui| {
                        ui.label("Name:");
                        ui.text_edit_singleline(&mut self.addon_import_name);
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut self.addon_import_glsl)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(5),
                    );
                    if ui.button("⚡ Convert GLSL → WGSL & Save to addons/").clicked() {
                        let wgsl = convert_glsl_to_wgsl(&self.addon_import_glsl);
                        let slug = self.addon_import_name.to_lowercase().replace(' ', "_");
                        let manifest = AddonManifest {
                            id: format!("user.{slug}"),
                            name: self.addon_import_name.clone(),
                            version: "0.1.0".into(),
                            author: "User".into(),
                            description: "Converted GLSL/Shadertoy Addon".into(),
                            operators: vec![AddonOperatorDef {
                                op_id: format!("user.{slug}.op"),
                                label: self.addon_import_name.clone(),
                                kind: AddonOpKind::TopFragment,
                                code: wgsl,
                                params: vec![AddonParamSpec {
                                    name: "param0".into(),
                                    default: 1.0,
                                    min: 0.0,
                                    max: 5.0,
                                }],
                            }],
                        };
                        match self.addons.save_addon_to_dir(std::path::Path::new("addons"), manifest) {
                            Ok(()) => self.status_msg = format!("Saved addon user.{slug} to addons/"),
                            Err(e) => self.status_msg = format!("Addon save error: {e}"),
                        }
                    }
                });
            self.show_addons_window = open;
        }

        ctx.request_repaint();
            return;
        }

        // Top Bar
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(Color32::from_rgb(56, 189, 248), "◆ PULSE");
                ui.separator();

                ui.menu_button("File", |ui| {
                    if ui.button("Open Patch (.json)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Pulse Patch", &["json"])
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
                            .add_filter("Pulse Patch", &["json"])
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
                        PresetKind::PbrMesh3D,
                        PresetKind::ComputeKaleidoscope,
                        PresetKind::InstaBlobTrack,
                        PresetKind::InstaCurlFlow,
                        PresetKind::InstaAsciiCrt,
                        PresetKind::LiveInputStudio,
                        PresetKind::ViralChromaticStreaks,
                        PresetKind::ViralHandConstellation,
                        PresetKind::ViralQuadSlitPortal,
                        PresetKind::ViralFeatureIds,
                        PresetKind::ParticleOpticalFlow,
                    ] {
                        if ui.button(preset.name()).clicked() {
                            self.load_project(build_preset(preset));
                            self.status_msg = "Loaded preset".into();
                            ui.close();
                        }
                    }
                });

                ui.separator();
                ui.toggle_value(&mut self.show_op_dock, "◧ OP Dock");
                ui.toggle_value(&mut self.show_addons_window, "🧩 Addons");
                if ui.button("+ Add (Tab)").clicked() {
                    self.show_quick_add = !self.show_quick_add;
                    self.quick_add_query.clear();
                }
                if ui.add_enabled(!self.undo_stack.is_empty(), egui::Button::new("↶")).on_hover_text("Undo (Ctrl+Z)").clicked() {
                    self.undo();
                }
                if ui.add_enabled(!self.redo_stack.is_empty(), egui::Button::new("↷")).on_hover_text("Redo (Ctrl+Y)").clicked() {
                    self.redo();
                }
                ui.toggle_value(&mut self.show_out_window, "🖥 Out");
                if ui.button("⛶ Perform (F1)").clicked() {
                    self.perform_mode = true;
                }

                ui.separator();
                ui.label(format!(
                    "FPS: {:.0} | Eval: {:.2}ms ({} ops) | Pool: {} tex ({} hits)",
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

        // Bottom Timeline Transport Bar
        egui::Panel::bottom("timeline_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(if self.paused { "▶ Play" } else { "⏸ Pause" }).clicked() {
                    self.paused = !self.paused;
                }
                if ui.button("⏭ Step").clicked() {
                    self.paused = true;
                    self.sim_time += 1.0 / 60.0;
                }
                if ui.button("⏮ Reset").clicked() {
                    self.sim_time = 0.0;
                    self.engine.chop_rt.frame_count = 0;
                }
                ui.separator();
                ui.label("BPM:");
                ui.add(egui::DragValue::new(&mut self.bpm).range(20.0..=240.0).speed(0.5));
                let beat = self.sim_time * (self.bpm / 60.0);
                let beat_col = if beat.fract() < 0.15 {
                    Color32::from_rgb(52, 211, 153)
                } else {
                    Color32::from_gray(75)
                };
                ui.colored_label(beat_col, "● BEAT");
                ui.separator();
                ui.monospace(format!(
                    "Time: {:06.2}s | Frame: {:05} | Beat: {:05.1}",
                    self.sim_time,
                    self.engine.chop_rt.frame_count,
                    beat
                ));
            });
        });

        // Left TouchDesigner-esque OP Create Dock
        if self.show_op_dock {
            egui::Panel::left("op_dock")
                .default_size(195.0)
                .show(ui, |ui| {
                    ui.strong("OP Create");
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (cat, items) in all_operator_catalog() {
                            let fam_col = items
                                .first()
                                .map(|(_, k)| k.family().wire_color())
                                .unwrap_or(Color32::WHITE);
                            egui::CollapsingHeader::new(egui::RichText::new(cat).color(fam_col).strong())
                                .default_open(cat.starts_with("TOP"))
                                .show(ui, |ui| {
                                    for (label, kind) in items {
                                        if ui.selectable_label(false, label).clicked() {
                                            self.push_undo();
                                            let id = self.next_node_id;
                                            self.next_node_id += 1;
                                            let pos = egui::pos2(
                                                (id as f32 * 40.0) % 400.0,
                                                (id as f32 * 25.0) % 240.0,
                                            );
                                            let sid = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                                                snarl.insert_node(pos, NodeData::new(id, kind))
                                            });
                                            self.selected_node = Some(sid);
                                        }
                                    }
                                });
                        }
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Macros (.pulse-comp.json)")
                                .color(Color32::from_rgb(251, 191, 36))
                                .strong(),
                        )
                        .default_open(false)
                        .show(ui, |ui| {
                            if ui.small_button("↻ Reload macros/").clicked() {
                                self.macros = scan_macros_dir(std::path::Path::new("macros"));
                            }
                            for (m_name, macro_def) in self.macros.clone() {
                                if ui.selectable_label(false, &m_name).clicked() {
                                    self.push_undo();
                                    let id = self.next_node_id;
                                    self.next_node_id += 1;
                                    let kind = macro_def.instantiate(&mut self.next_node_id);
                                    let pos = egui::pos2(
                                        (id as f32 * 40.0) % 400.0,
                                        (id as f32 * 25.0) % 240.0,
                                    );
                                    let sid = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                                        snarl.insert_node(pos, NodeData::new(id, kind))
                                    });
                                    self.selected_node = Some(sid);
                                }
                            }
                        });
                    });
                });
        }

        // Right Inspector + Out Monitor Panel
        egui::Panel::right("inspector_panel")
            .default_size(335.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Output Monitor");
                    if let Some(ref tex) = self.engine.out_texture {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.weak(format!("{}×{}", tex.width, tex.height));
                        });
                    }
                });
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
                    ui.painter().rect_filled(rect, 4.0, Color32::from_gray(16));
                }

                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(sid) = self.selected_node {
                        let engine_ref = &self.engine;
                        let found = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                            if let Some(node) = snarl.get_node_mut(sid) {
                                show_inspector(ui, node, engine_ref);
                                true
                            } else {
                                false
                            }
                        });
                        if !found {
                            self.selected_node = None;
                        }
                    } else {
                        ui.weak("Select a node, use the OP Dock, or press Tab to add operators.");
                    }
                });
            });

        // Central Node Graph + Sub-Network Breadcrumb Bar
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(9, 11, 16)))
            .show(ui, |ui| {
                if !self.nav_path.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        if ui.button("🌐 / root").clicked() {
                            self.nav_path.clear();
                            self.selected_node = None;
                        }
                        let mut pop_to: Option<usize> = None;
                        for (idx, (_, name)) in self.nav_path.iter().enumerate() {
                            ui.label("›");
                            if ui.button(format!("📦 {name}")).clicked() {
                                pop_to = Some(idx + 1);
                            }
                        }
                        if let Some(len) = pop_to {
                            self.nav_path.truncate(len);
                            self.selected_node = None;
                        }
                        if ui.button("↑ Up").clicked() {
                            self.nav_path.pop();
                            self.selected_node = None;
                        }
                    });
                    ui.separator();
                }

                let mut enter_subnetwork: Option<NodeId> = None;
                {
                    let mut viewer = PrismSnarlViewer {
                        engine: &self.engine,
                        target_format: self.target_format,
                        selected_node: &mut self.selected_node,
                        next_node_id: &mut self.next_node_id,
                        enter_subnetwork: &mut enter_subnetwork,
                    };
                    let snarl_id = ui.make_persistent_id("pulse_snarl_canvas");
                    with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                        SnarlWidget::new()
                            .id(snarl_id)
                            .style(pulse_snarl_style())
                            .show(snarl, &mut viewer, ui);
                    });
                }
                if let Some(sid) = enter_subnetwork {
                    let label = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                        snarl
                            .get_node(sid)
                            .map(|n| n.name.clone())
                            .unwrap_or_else(|| "Subnetwork".into())
                    });
                    self.nav_path.push((sid, label));
                    self.selected_node = None;
                }
            });

        // Tab Quick-Add Operator Palette
        if self.show_quick_add {
            egui::Window::new("Quick Add Operator")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    let resp = ui.text_edit_singleline(&mut self.quick_add_query);
                    resp.request_focus();
                    ui.separator();
                    let q = self.quick_add_query.to_lowercase();
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (cat, items) in all_operator_catalog() {
                            for (label, kind) in items {
                                let full = format!("{cat} {label}");
                                if q.is_empty() || full.to_lowercase().contains(&q) {
                                    if ui
                                        .button(format!("[{}] {}", kind.family().label(), label))
                                        .clicked()
                                    {
                                        self.push_undo();
                                        let id = self.next_node_id;
                                        self.next_node_id += 1;
                                        let pos = egui::pos2(
                                            (id as f32 * 25.0) % 300.0,
                                            (id as f32 * 18.0) % 200.0,
                                        );
                                        let sid = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                                            snarl.insert_node(pos, NodeData::new(id, kind))
                                        });
                                        self.selected_node = Some(sid);
                                        self.show_quick_add = false;
                                    }
                                }
                            }
                        }
                    });
                });
        }

        // Addons & GLSL->WGSL Converter Window
        if self.show_addons_window {
            let mut open = self.show_addons_window;
            egui::Window::new("🧩 Pulse Addons & Shader Importer")
                .open(&mut open)
                .default_width(480.0)
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(&self.addons.last_status);
                        if ui.button("↻ Reload addons/").clicked() {
                            self.addons.scan_dir(std::path::Path::new("addons"));
                        }
                    });
                    ui.separator();
                    ui.strong("Installed Addons (click operator to spawn):");
                    egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        let addons_snap = self.addons.addons.clone();
                        for addon in addons_snap {
                            ui.group(|ui| {
                                ui.label(format!("{} v{} by {}", addon.name, addon.version, addon.author));
                                ui.horizontal_wrapped(|ui| {
                                    for op in addon.operators {
                                        if ui.button(format!("+ {}", op.label)).clicked() {
                                            self.push_undo();
                                            let id = self.next_node_id;
                                            self.next_node_id += 1;
                                            let kind = match op.kind {
                                                AddonOpKind::TopFragment => NodeKind::AddonTop {
                                                    op_id: op.op_id.clone(),
                                                    label: op.label.clone(),
                                                    wgsl_code: op.code.clone(),
                                                    params: op.params.iter().map(|p| (p.name.clone(), p.default, p.min, p.max)).collect(),
                                                },
                                                AddonOpKind::TopCompute => NodeKind::ComputeShader {
                                                    wgsl_code: op.code.clone(),
                                                },
                                                AddonOpKind::ChopRhai => NodeKind::RhaiScript {
                                                    script: op.code.clone(),
                                                },
                                            };
                                            let pos = egui::pos2((id as f32 * 35.0) % 320.0, (id as f32 * 20.0) % 220.0);
                                            let sid = with_active_snarl(&mut self.snarl, &self.nav_path, |snarl| {
                                                snarl.insert_node(pos, NodeData::new(id, kind))
                                            });
                                            self.selected_node = Some(sid);
                                        }
                                    }
                                });
                            });
                        }
                    });

                    ui.separator();
                    ui.strong("Import GLSL / Shadertoy → Convert to Pulse WGSL Addon:");
                    ui.horizontal(|ui| {
                        ui.label("Name:");
                        ui.text_edit_singleline(&mut self.addon_import_name);
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut self.addon_import_glsl)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(5),
                    );
                    if ui.button("⚡ Convert GLSL → WGSL & Save to addons/").clicked() {
                        let wgsl = convert_glsl_to_wgsl(&self.addon_import_glsl);
                        let slug = self.addon_import_name.to_lowercase().replace(' ', "_");
                        let manifest = AddonManifest {
                            id: format!("user.{slug}"),
                            name: self.addon_import_name.clone(),
                            version: "0.1.0".into(),
                            author: "User".into(),
                            description: "Converted GLSL/Shadertoy Addon".into(),
                            operators: vec![AddonOperatorDef {
                                op_id: format!("user.{slug}.op"),
                                label: self.addon_import_name.clone(),
                                kind: AddonOpKind::TopFragment,
                                code: wgsl,
                                params: vec![AddonParamSpec {
                                    name: "param0".into(),
                                    default: 1.0,
                                    min: 0.0,
                                    max: 5.0,
                                }],
                            }],
                        };
                        match self.addons.save_addon_to_dir(std::path::Path::new("addons"), manifest) {
                            Ok(()) => self.status_msg = format!("Saved addon user.{slug} to addons/"),
                            Err(e) => self.status_msg = format!("Addon save error: {e}"),
                        }
                    }
                });
            self.show_addons_window = open;
        }

        ctx.request_repaint();
    }
}

fn main() -> eframe::Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    let default_preset = match cli.preset.as_deref() {
        Some("raymarch") => PresetKind::Raymarch3D,
        Some("custom") => PresetKind::CustomWgslRhai,
        Some("pbr") => PresetKind::PbrMesh3D,
        Some("compute") => PresetKind::ComputeKaleidoscope,
        Some("blob") => PresetKind::InstaBlobTrack,
        Some("curl") => PresetKind::InstaCurlFlow,
        Some("ascii") => PresetKind::InstaAsciiCrt,
        Some("live") => PresetKind::LiveInputStudio,
        Some("streaks") => PresetKind::ViralChromaticStreaks,
        Some("hands") => PresetKind::ViralHandConstellation,
        Some("portal") => PresetKind::ViralQuadSlitPortal,
        Some("features") => PresetKind::ViralFeatureIds,
        Some("particles") => PresetKind::ParticleOpticalFlow,
        _ => PresetKind::FeedbackFluid,
    };

    let (project, standalone) = if let Some(ref path) = cli.play {
        let proj = ProjectFile::load_from_path(path).unwrap_or_else(|e| {
            eprintln!("Failed to load {}: {e}", path.display());
            build_preset(default_preset)
        });
        (proj, true)
    } else {
        (build_preset(default_preset), false)
    };

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1580.0, 940.0])
            .with_title(if standalone {
                "Pulse Player"
            } else {
                "Pulse — Real-Time Visual Synthesis"
            })
            .with_fullscreen(standalone && cli.fullscreen),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    let screenshot_path = cli.screenshot.clone();
    let gif_path = cli.capture_gif.clone();
    eframe::run_native(
        "Pulse",
        options,
        Box::new(move |cc| {
            Ok(Box::new(PrismApp::new(
                cc,
                project,
                standalone,
                screenshot_path,
                gif_path,
            )))
        }),
    )
}
