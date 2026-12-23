use crate::nodes::{
    BlendMode, LfoWaveform, NodeData, NodeKind, ParamBinding, SdfCombineOp, SdfShape,
};
use egui_snarl::{InPinId, OutPinId, Snarl};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: String,
    pub next_node_id: u64,
    pub snarl: Snarl<NodeData>,
}

impl ProjectFile {
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let json = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }
}

/// Reusable encapsulated BaseComp macro saved as `.pulse-comp.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PulseCompMacro {
    pub version: String,
    pub label: String,
    pub notes: String,
    pub subnetwork: Snarl<NodeData>,
}

fn remap_snarl_ids(snarl: &Snarl<NodeData>, next_node_id: &mut u64) -> Snarl<NodeData> {
    let mut cloned = snarl.clone();
    let mut id_map: HashMap<u64, u64> = HashMap::new();
    let sids: Vec<_> = cloned.node_ids().map(|(sid, _)| sid).collect();

    for &sid in &sids {
        let old_id = cloned[sid].id;
        let new_id = *next_node_id;
        *next_node_id += 1;
        id_map.insert(old_id, new_id);
        cloned[sid].id = new_id;
        if let NodeKind::BaseComp { subnetwork, .. } = &mut cloned[sid].kind {
            **subnetwork = remap_snarl_ids(subnetwork, next_node_id);
        }
    }

    for &sid in &sids {
        for binding in cloned[sid].bindings.values_mut() {
            if let Some(&mapped) = id_map.get(&binding.source_node_id) {
                binding.source_node_id = mapped;
            }
        }
    }

    cloned
}

impl PulseCompMacro {
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let json = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub fn instantiate(&self, next_node_id: &mut u64) -> NodeKind {
        NodeKind::BaseComp {
            label: self.label.clone(),
            notes: self.notes.clone(),
            subnetwork: Box::new(remap_snarl_ids(&self.subnetwork, next_node_id)),
        }
    }
}

pub fn scan_macros_dir(dir: &Path) -> Vec<(String, PulseCompMacro)> {
    let mut out = Vec::new();
    if !dir.exists() {
        let _ = std::fs::create_dir_all(dir);
        return out;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let is_macro = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.ends_with(".pulse-comp.json") || n.ends_with(".json"))
                .unwrap_or(false);
            if is_macro {
                if let Ok(m) = PulseCompMacro::load_from_path(&p) {
                    out.push((m.label.clone(), m));
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub enum PresetKind {
    FeedbackFluid,
    Raymarch3D,
    CustomWgslRhai,
    PbrMesh3D,
    ComputeKaleidoscope,
    InstaBlobTrack,
    InstaCurlFlow,
    InstaAsciiCrt,
    LiveInputStudio,
    ViralChromaticStreaks,
    ViralHandConstellation,
    ViralQuadSlitPortal,
    ViralFeatureIds,
    ParticleOpticalFlow,
}

impl PresetKind {
    pub fn name(&self) -> &'static str {
        match self {
            PresetKind::FeedbackFluid => "Feedback Fluid (Audio-Reactive)",
            PresetKind::Raymarch3D => "3D SDF Raymarcher + LFO",
            PresetKind::CustomWgslRhai => "Live WGSL + Rhai Script",
            PresetKind::PbrMesh3D => "3D PBR Mesh (Instanced + Textured)",
            PresetKind::ComputeKaleidoscope => "WGSL Compute + Kaleidoscope",
            PresetKind::InstaBlobTrack => "Insta: Blob Track + Cyber HUD",
            PresetKind::InstaCurlFlow => "Insta: Curl Flow-Field Trails",
            PresetKind::InstaAsciiCrt => "Insta: Kinetic ASCII + CRT",
            PresetKind::LiveInputStudio => "Live Input (Webcam + Audio FFT)",
            PresetKind::ViralChromaticStreaks => "Viral 1: Chromatic Fluid Streaks",
            PresetKind::ViralHandConstellation => "Viral 2: Hand Constellation Web",
            PresetKind::ViralQuadSlitPortal => "Viral 3: Quad-Warp Slit Portal",
            PresetKind::ViralFeatureIds => "Viral 4: Dense Feature ID Track",
            PresetKind::ParticleOpticalFlow => "100K GPU Particles + Optical Flow",
        }
    }
}

fn alloc_node(
    snarl: &mut Snarl<NodeData>,
    next_id: &mut u64,
    kind: NodeKind,
    pos: egui::Pos2,
) -> (egui_snarl::NodeId, u64) {
    let id = *next_id;
    *next_id += 1;
    let sid = snarl.insert_node(pos, NodeData::new(id, kind));
    (sid, id)
}

pub fn build_preset(preset: PresetKind) -> ProjectFile {
    let mut snarl = Snarl::new();
    let mut next_id = 1u64;

    match preset {
        PresetKind::FeedbackFluid => {
            let (audio_s, audio_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::AudioIn {
                    gain: 2.0,
                    beat_threshold: 1.3,
                    smoothing: 0.5,
                },
                egui::pos2(-320.0, -180.0),
            );
            let _ = audio_s;
            let (lfo_s, lfo_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Lfo {
                    waveform: LfoWaveform::Sine,
                    frequency: 0.35,
                    amplitude: 0.04,
                    offset: 0.03,
                    phase: 0.0,
                },
                egui::pos2(-320.0, 20.0),
            );
            let _ = lfo_s;

            let (noise_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Noise {
                    scale: 4.5,
                    speed: 0.45,
                    octaves: 5,
                    seed: 1.0,
                    monochrome: false,
                },
                egui::pos2(-30.0, -210.0),
            );

            let (ramp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Ramp {
                    angle: 35.0,
                    phase: 0.0,
                    color_a: [0.08, 0.25, 0.9, 1.0],
                    color_b: [0.95, 0.2, 0.55, 1.0],
                },
                egui::pos2(-30.0, 20.0),
            );

            let (disp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Displace {
                    strength: [0.05, 0.05],
                    midpoint: 0.5,
                },
                egui::pos2(260.0, -80.0),
            );
            snarl[disp_s].bindings.insert(
                "sx".into(),
                ParamBinding {
                    source_node_id: lfo_id,
                    channel_index: 0,
                    channel_name: "lfo".into(),
                    scale: 1.0,
                    offset: 0.0,
                },
            );

            let (fb_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Feedback {
                    decay: 0.93,
                    reset: false,
                },
                egui::pos2(550.0, 140.0),
            );

            let (xf_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Transform {
                    translate: [0.0, 0.0],
                    rotate_deg: 1.2,
                    scale: [1.015, 1.015],
                },
                egui::pos2(840.0, 140.0),
            );
            snarl[xf_s].bindings.insert(
                "rotate".into(),
                ParamBinding {
                    source_node_id: audio_id,
                    channel_index: 1,
                    channel_name: "bass".into(),
                    scale: 6.0,
                    offset: 0.4,
                },
            );

            let (comp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Composite {
                    mode: BlendMode::Screen,
                    opacity: 0.78,
                },
                egui::pos2(550.0, -80.0),
            );

            let (lvl_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Level {
                    brightness: 0.0,
                    contrast: 1.15,
                    gamma: 1.05,
                    saturation: 1.25,
                },
                egui::pos2(840.0, -80.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(1130.0, -80.0),
            );

            snarl.connect(OutPinId { node: ramp_s, output: 0 }, InPinId { node: disp_s, input: 0 });
            snarl.connect(OutPinId { node: noise_s, output: 0 }, InPinId { node: disp_s, input: 1 });
            snarl.connect(OutPinId { node: disp_s, output: 0 }, InPinId { node: comp_s, input: 0 });
            snarl.connect(OutPinId { node: xf_s, output: 0 }, InPinId { node: comp_s, input: 1 });
            snarl.connect(OutPinId { node: comp_s, output: 0 }, InPinId { node: fb_s, input: 0 });
            snarl.connect(OutPinId { node: fb_s, output: 0 }, InPinId { node: xf_s, input: 0 });
            snarl.connect(OutPinId { node: comp_s, output: 0 }, InPinId { node: lvl_s, input: 0 });
            snarl.connect(OutPinId { node: lvl_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::Raymarch3D => {
            let (lfo_s, lfo_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Lfo {
                    waveform: LfoWaveform::Sine,
                    frequency: 0.6,
                    amplitude: 1.1,
                    offset: 0.0,
                    phase: 0.0,
                },
                egui::pos2(-280.0, -180.0),
            );
            let _ = lfo_s;

            let (prim_a, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::SdfPrimitive {
                    shape: SdfShape::Torus,
                    position: [0.0, 0.0, 0.0],
                    size: [0.95, 0.65, 0.3],
                    color: [0.2, 0.85, 0.95],
                },
                egui::pos2(-40.0, -140.0),
            );

            let (prim_b, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::SdfPrimitive {
                    shape: SdfShape::Sphere,
                    position: [0.0, 0.0, 0.0],
                    size: [0.55, 0.55, 0.55],
                    color: [0.98, 0.35, 0.65],
                },
                egui::pos2(-40.0, 40.0),
            );
            snarl[prim_b].bindings.insert(
                "px".into(),
                ParamBinding {
                    source_node_id: lfo_id,
                    channel_index: 0,
                    channel_name: "lfo".into(),
                    scale: 1.0,
                    offset: 0.0,
                },
            );

            let (comb_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::SdfCombine {
                    op: SdfCombineOp::SmoothUnion,
                    smooth_k: 0.45,
                },
                egui::pos2(220.0, -60.0),
            );

            let (cam_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Camera {
                    position: [0.0, 1.4, 3.6],
                    target: [0.0, 0.0, 0.0],
                    fov_deg: 50.0,
                },
                egui::pos2(220.0, 120.0),
            );

            let (rm_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::RaymarchRender {
                    max_steps: 72,
                    ambient: 0.18,
                    glow: 0.65,
                },
                egui::pos2(480.0, 0.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(740.0, 0.0),
            );

            snarl.connect(OutPinId { node: prim_a, output: 0 }, InPinId { node: comb_s, input: 0 });
            snarl.connect(OutPinId { node: prim_b, output: 0 }, InPinId { node: comb_s, input: 1 });
            snarl.connect(OutPinId { node: comb_s, output: 0 }, InPinId { node: rm_s, input: 0 });
            snarl.connect(OutPinId { node: cam_s, output: 0 }, InPinId { node: rm_s, input: 1 });
            snarl.connect(OutPinId { node: rm_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::CustomWgslRhai => {
            let (rhai_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::RhaiScript {
                    script: "let pulse = (time * 2.0).sin() * 0.5 + 0.5;\npulse * 2.0 + 0.5".into(),
                },
                egui::pos2(-240.0, -100.0),
            );
            let _ = rhai_s;

            let (shader_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CustomShader {
                    wgsl_code: NodeKind::default_custom_wgsl(),
                },
                egui::pos2(40.0, -40.0),
            );

            let (edge_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Edge {
                    strength: 1.8,
                    threshold: 0.05,
                },
                egui::pos2(300.0, 60.0),
            );

            let (comp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Composite {
                    mode: BlendMode::Add,
                    opacity: 0.6,
                },
                egui::pos2(540.0, -40.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(780.0, -40.0),
            );

            snarl.connect(OutPinId { node: shader_s, output: 0 }, InPinId { node: edge_s, input: 0 });
            snarl.connect(OutPinId { node: shader_s, output: 0 }, InPinId { node: comp_s, input: 0 });
            snarl.connect(OutPinId { node: edge_s, output: 0 }, InPinId { node: comp_s, input: 1 });
            snarl.connect(OutPinId { node: comp_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::PbrMesh3D => {
            let (speed_s, speed_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::SpeedChop {
                    rate: 35.0,
                    reset: false,
                },
                egui::pos2(-300.0, -180.0),
            );
            let _ = speed_s;

            let (torus_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::TorusSop {
                    major_radius: 0.52,
                    minor_radius: 0.18,
                    rings: 18,
                    segments: 28,
                },
                egui::pos2(-340.0, 0.0),
            );

            let (noise_sop, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::NoiseSop {
                    amplitude: 0.08,
                    frequency: 4.0,
                    speed: 2.0,
                },
                egui::pos2(-120.0, 0.0),
            );

            let (copy_sop, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CopySop {
                    count: 10,
                    radius: 1.45,
                    height_step: 0.06,
                    twist_deg: 28.0,
                },
                egui::pos2(100.0, 0.0),
            );

            let (ramp_mat, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Ramp {
                    angle: 45.0,
                    phase: 0.0,
                    color_a: [0.15, 0.9, 1.0, 1.0],
                    color_b: [0.95, 0.25, 0.75, 1.0],
                },
                egui::pos2(-120.0, 200.0),
            );

            let (mat_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::PbrMat {
                    base_color: [1.0, 1.0, 1.0, 1.0],
                    metallic: 0.78,
                    roughness: 0.2,
                    emissive: [0.02, 0.06, 0.12],
                },
                egui::pos2(140.0, 200.0),
            );

            let (geo_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::GeometryComp {
                    translate: [0.0, 0.0, 0.0],
                    rotate_deg: [22.0, 0.0, 0.0],
                    scale: [1.0, 1.0, 1.0],
                },
                egui::pos2(380.0, 80.0),
            );
            snarl[geo_s].bindings.insert(
                "ry".into(),
                ParamBinding {
                    source_node_id: speed_id,
                    channel_index: 0,
                    channel_name: "speed".into(),
                    scale: 1.0,
                    offset: 0.0,
                },
            );

            let (cam_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Camera {
                    position: [0.0, 2.0, 4.6],
                    target: [0.0, 0.0, 0.0],
                    fov_deg: 48.0,
                },
                egui::pos2(380.0, -140.0),
            );

            let (render_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::RenderTop {
                    ambient: 0.22,
                    exposure: 1.25,
                },
                egui::pos2(660.0, 0.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(950.0, 0.0),
            );

            snarl.connect(OutPinId { node: torus_s, output: 0 }, InPinId { node: noise_sop, input: 0 });
            snarl.connect(OutPinId { node: noise_sop, output: 0 }, InPinId { node: copy_sop, input: 0 });
            snarl.connect(OutPinId { node: copy_sop, output: 0 }, InPinId { node: geo_s, input: 0 });
            snarl.connect(OutPinId { node: ramp_mat, output: 0 }, InPinId { node: mat_s, input: 0 });
            snarl.connect(OutPinId { node: mat_s, output: 0 }, InPinId { node: geo_s, input: 1 });
            snarl.connect(OutPinId { node: geo_s, output: 0 }, InPinId { node: render_s, input: 0 });
            snarl.connect(OutPinId { node: cam_s, output: 0 }, InPinId { node: render_s, input: 1 });
            snarl.connect(OutPinId { node: render_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::ComputeKaleidoscope => {
            let (lfo_s, lfo_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Lfo {
                    waveform: LfoWaveform::Sine,
                    frequency: 0.25,
                    amplitude: 45.0,
                    offset: 0.0,
                    phase: 0.0,
                },
                egui::pos2(-280.0, -140.0),
            );
            let (trail_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::TrailChop { length: 96 },
                egui::pos2(-20.0, -140.0),
            );

            let (comp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::ComputeShader {
                    wgsl_code: NodeKind::default_compute_wgsl(),
                },
                egui::pos2(-20.0, 40.0),
            );

            let (mir_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::MirrorTop {
                    segments: 8,
                    angle_deg: 0.0,
                    zoom: 1.1,
                },
                egui::pos2(280.0, 40.0),
            );
            snarl[mir_s].bindings.insert(
                "angle".into(),
                ParamBinding {
                    source_node_id: lfo_id,
                    channel_index: 0,
                    channel_name: "lfo".into(),
                    scale: 1.0,
                    offset: 0.0,
                },
            );

            let (txt_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::TextTop {
                    text: "PULSE".into(),
                    scale: 5.0,
                    pos: [0.35, 0.45],
                    color: [1.0, 1.0, 1.0, 0.9],
                },
                egui::pos2(280.0, 250.0),
            );

            let (over_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Composite {
                    mode: BlendMode::Add,
                    opacity: 0.75,
                },
                egui::pos2(580.0, 80.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(880.0, 80.0),
            );

            snarl.connect(OutPinId { node: lfo_s, output: 0 }, InPinId { node: trail_s, input: 0 });
            snarl.connect(OutPinId { node: comp_s, output: 0 }, InPinId { node: mir_s, input: 0 });
            snarl.connect(OutPinId { node: mir_s, output: 0 }, InPinId { node: over_s, input: 0 });
            snarl.connect(OutPinId { node: txt_s, output: 0 }, InPinId { node: over_s, input: 1 });
            snarl.connect(OutPinId { node: over_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::InstaBlobTrack => {
            let (audio_s, audio_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::AudioIn {
                    gain: 2.2,
                    beat_threshold: 1.3,
                    smoothing: 0.45,
                },
                egui::pos2(-320.0, -180.0),
            );
            let _ = audio_s;

            let (part_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CurlParticles {
                    speed: 1.1,
                    turbulence: 1.5,
                    particle_size: 0.028,
                    energy: 0.6,
                },
                egui::pos2(-20.0, 20.0),
            );
            snarl[part_s].bindings.insert(
                "energy".into(),
                ParamBinding {
                    source_node_id: audio_id,
                    channel_index: 1,
                    channel_name: "bass".into(),
                    scale: 2.5,
                    offset: 0.4,
                },
            );

            let (blob_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::BlobTrack {
                    threshold: 0.35,
                    box_scale: 0.95,
                    bg_mix: 0.85,
                },
                egui::pos2(280.0, 20.0),
            );

            let (crt_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CrtGlitch {
                    rgb_split: 0.008,
                    glitch: 0.25,
                    scanlines: 0.22,
                    curvature: 0.1,
                },
                egui::pos2(580.0, 20.0),
            );
            snarl[crt_s].bindings.insert(
                "rgb_split".into(),
                ParamBinding {
                    source_node_id: audio_id,
                    channel_index: 4,
                    channel_name: "beat".into(),
                    scale: 0.025,
                    offset: 0.005,
                },
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(880.0, 20.0),
            );

            snarl.connect(OutPinId { node: part_s, output: 0 }, InPinId { node: blob_s, input: 0 });
            snarl.connect(OutPinId { node: blob_s, output: 0 }, InPinId { node: crt_s, input: 0 });
            snarl.connect(OutPinId { node: crt_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::InstaCurlFlow => {
            let (audio_s, audio_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::AudioIn {
                    gain: 2.0,
                    beat_threshold: 1.3,
                    smoothing: 0.5,
                },
                egui::pos2(-320.0, -180.0),
            );
            let _ = audio_s;

            let (part_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CurlParticles {
                    speed: 1.4,
                    turbulence: 1.8,
                    particle_size: 0.018,
                    energy: 0.7,
                },
                egui::pos2(-20.0, -60.0),
            );
            snarl[part_s].bindings.insert(
                "energy".into(),
                ParamBinding {
                    source_node_id: audio_id,
                    channel_index: 1,
                    channel_name: "bass".into(),
                    scale: 3.0,
                    offset: 0.5,
                },
            );

            let (fb_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Feedback {
                    decay: 0.94,
                    reset: false,
                },
                egui::pos2(280.0, 160.0),
            );

            let (xf_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Transform {
                    translate: [0.0, 0.0],
                    rotate_deg: 0.8,
                    scale: [1.012, 1.012],
                },
                egui::pos2(580.0, 160.0),
            );

            let (comp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Composite {
                    mode: BlendMode::Screen,
                    opacity: 0.88,
                },
                egui::pos2(280.0, -60.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(580.0, -60.0),
            );

            snarl.connect(OutPinId { node: part_s, output: 0 }, InPinId { node: comp_s, input: 0 });
            snarl.connect(OutPinId { node: xf_s, output: 0 }, InPinId { node: comp_s, input: 1 });
            snarl.connect(OutPinId { node: comp_s, output: 0 }, InPinId { node: fb_s, input: 0 });
            snarl.connect(OutPinId { node: fb_s, output: 0 }, InPinId { node: xf_s, input: 0 });
            snarl.connect(OutPinId { node: comp_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::InstaAsciiCrt => {
            let (speed_s, speed_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::SpeedChop {
                    rate: 45.0,
                    reset: false,
                },
                egui::pos2(-320.0, -180.0),
            );
            let _ = speed_s;

            let (torus_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::TorusSop {
                    major_radius: 1.05,
                    minor_radius: 0.38,
                    rings: 20,
                    segments: 32,
                },
                egui::pos2(-320.0, 0.0),
            );

            let (mat_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::PbrMat {
                    base_color: [0.2, 0.95, 0.75, 1.0],
                    metallic: 0.7,
                    roughness: 0.25,
                    emissive: [0.05, 0.2, 0.15],
                },
                egui::pos2(-320.0, 180.0),
            );

            let (geo_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::GeometryComp {
                    translate: [0.0, 0.0, 0.0],
                    rotate_deg: [30.0, 0.0, 0.0],
                    scale: [1.0, 1.0, 1.0],
                },
                egui::pos2(-20.0, 60.0),
            );
            snarl[geo_s].bindings.insert(
                "ry".into(),
                ParamBinding {
                    source_node_id: speed_id,
                    channel_index: 0,
                    channel_name: "speed".into(),
                    scale: 1.0,
                    offset: 0.0,
                },
            );

            let (render_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::RenderTop {
                    ambient: 0.25,
                    exposure: 1.3,
                },
                egui::pos2(280.0, 60.0),
            );

            let (ascii_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::AsciiHalftone {
                    density: 46.0,
                    contrast: 1.4,
                    monochrome: false,
                },
                egui::pos2(580.0, 60.0),
            );

            let (crt_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CrtGlitch {
                    rgb_split: 0.006,
                    glitch: 0.18,
                    scanlines: 0.3,
                    curvature: 0.12,
                },
                egui::pos2(880.0, 60.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(1180.0, 60.0),
            );

            snarl.connect(OutPinId { node: torus_s, output: 0 }, InPinId { node: geo_s, input: 0 });
            snarl.connect(OutPinId { node: mat_s, output: 0 }, InPinId { node: geo_s, input: 1 });
            snarl.connect(OutPinId { node: geo_s, output: 0 }, InPinId { node: render_s, input: 0 });
            snarl.connect(OutPinId { node: render_s, output: 0 }, InPinId { node: ascii_s, input: 0 });
            snarl.connect(OutPinId { node: ascii_s, output: 0 }, InPinId { node: crt_s, input: 0 });
            snarl.connect(OutPinId { node: crt_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::LiveInputStudio => {
            let (audio_s, audio_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::AudioIn {
                    gain: 2.5,
                    beat_threshold: 1.25,
                    smoothing: 0.4,
                },
                egui::pos2(-320.0, -180.0),
            );
            let _ = audio_s;

            let (cam_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Webcam {
                    device_index: 0,
                    active: true,
                },
                egui::pos2(-20.0, -60.0),
            );

            let (noise_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Noise {
                    scale: 6.0,
                    speed: 0.8,
                    octaves: 4,
                    seed: 2.0,
                    monochrome: false,
                },
                egui::pos2(-20.0, 140.0),
            );

            let (disp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Displace {
                    strength: [0.02, 0.02],
                    midpoint: 0.5,
                },
                egui::pos2(280.0, 20.0),
            );
            snarl[disp_s].bindings.insert(
                "sx".into(),
                ParamBinding {
                    source_node_id: audio_id,
                    channel_index: 1,
                    channel_name: "bass".into(),
                    scale: 0.15,
                    offset: 0.01,
                },
            );

            let (blob_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::BlobTrack {
                    threshold: 0.35,
                    box_scale: 0.9,
                    bg_mix: 0.9,
                },
                egui::pos2(580.0, 20.0),
            );

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(880.0, 20.0),
            );

            snarl.connect(OutPinId { node: cam_s, output: 0 }, InPinId { node: disp_s, input: 0 });
            snarl.connect(OutPinId { node: noise_s, output: 0 }, InPinId { node: disp_s, input: 1 });
            snarl.connect(OutPinId { node: disp_s, output: 0 }, InPinId { node: blob_s, input: 0 });
            snarl.connect(OutPinId { node: blob_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::ViralChromaticStreaks => {
            let (rf_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::ReactionFluid {
                    swirl: 4.2,
                    dispersion: 0.35,
                    contrast: 2.4,
                    speed: 1.5,
                },
                egui::pos2(-120.0, 0.0),
            );
            let (crt_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CrtGlitch {
                    rgb_split: 0.014,
                    glitch: 0.12,
                    scanlines: 0.18,
                    curvature: 0.08,
                },
                egui::pos2(200.0, 0.0),
            );
            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(520.0, 0.0),
            );
            snarl.connect(OutPinId { node: rf_s, output: 0 }, InPinId { node: crt_s, input: 0 });
            snarl.connect(OutPinId { node: crt_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::ViralHandConstellation => {
            let (hand_s, hand_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::HandTrackChop {
                    animate: true,
                    speed: 1.2,
                },
                egui::pos2(-280.0, -160.0),
            );
            let _ = hand_s;
            let (ramp_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Ramp {
                    angle: 15.0,
                    phase: 0.0,
                    color_a: [0.12, 0.14, 0.22, 1.0],
                    color_b: [0.22, 0.24, 0.32, 1.0],
                },
                egui::pos2(-20.0, 20.0),
            );
            let (con_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Constellation {
                    bg_mix: 0.9,
                    spread: 0.14,
                    web_alpha: 0.9,
                    hand_a: [0.58, 0.28],
                    hand_b: [0.42, 0.72],
                },
                egui::pos2(280.0, 20.0),
            );
            snarl[con_s].bindings.insert("ax".into(), ParamBinding { source_node_id: hand_id, channel_index: 0, channel_name: "handA_x".into(), scale: 1.0, offset: 0.0 });
            snarl[con_s].bindings.insert("ay".into(), ParamBinding { source_node_id: hand_id, channel_index: 1, channel_name: "handA_y".into(), scale: 1.0, offset: 0.0 });
            snarl[con_s].bindings.insert("bx".into(), ParamBinding { source_node_id: hand_id, channel_index: 2, channel_name: "handB_x".into(), scale: 1.0, offset: 0.0 });
            snarl[con_s].bindings.insert("by".into(), ParamBinding { source_node_id: hand_id, channel_index: 3, channel_name: "handB_y".into(), scale: 1.0, offset: 0.0 });

            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(580.0, 20.0),
            );
            snarl.connect(OutPinId { node: ramp_s, output: 0 }, InPinId { node: con_s, input: 0 });
            snarl.connect(OutPinId { node: con_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::ViralQuadSlitPortal => {
            let (slit_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::SlitScan {
                    speed: 2.2,
                    slices: 32.0,
                    stretch: 0.12,
                    rgb_disp: 0.015,
                },
                egui::pos2(40.0, -80.0),
            );
            let (ramp_fg, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Ramp {
                    angle: 45.0,
                    phase: 0.0,
                    color_a: [0.1, 0.9, 0.45, 1.0],
                    color_b: [0.95, 0.45, 0.1, 1.0],
                },
                egui::pos2(-240.0, -80.0),
            );
            let (bg_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Ramp {
                    angle: 120.0,
                    phase: 0.0,
                    color_a: [0.06, 0.08, 0.16, 1.0],
                    color_b: [0.18, 0.14, 0.35, 1.0],
                },
                egui::pos2(40.0, 120.0),
            );
            let (qw_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::QuadWarp {
                    tl: [0.30, 0.34],
                    tr: [0.82, 0.24],
                    br: [0.74, 0.68],
                    bl: [0.34, 0.50],
                },
                egui::pos2(340.0, 20.0),
            );
            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(640.0, 20.0),
            );
            snarl.connect(OutPinId { node: ramp_fg, output: 0 }, InPinId { node: slit_s, input: 0 });
            snarl.connect(OutPinId { node: slit_s, output: 0 }, InPinId { node: qw_s, input: 0 });
            snarl.connect(OutPinId { node: bg_s, output: 0 }, InPinId { node: qw_s, input: 1 });
            snarl.connect(OutPinId { node: qw_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::ViralFeatureIds => {
            let (part_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::CurlParticles {
                    speed: 1.2,
                    turbulence: 1.6,
                    particle_size: 0.028,
                    energy: 0.8,
                },
                egui::pos2(-40.0, 0.0),
            );
            let (ft_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::FeatureTrack {
                    threshold: 0.22,
                    density: 20.0,
                    show_lines: true,
                    bg_mix: 0.75,
                },
                egui::pos2(260.0, 0.0),
            );
            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(560.0, 0.0),
            );
            snarl.connect(OutPinId { node: part_s, output: 0 }, InPinId { node: ft_s, input: 0 });
            snarl.connect(OutPinId { node: ft_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }

        PresetKind::ParticleOpticalFlow => {
            let (mouse_s, mouse_id) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::MouseChop,
                egui::pos2(-320.0, -180.0),
            );
            let _ = mouse_s;
            let (noise_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Noise {
                    scale: 5.0,
                    speed: 0.9,
                    octaves: 4,
                    seed: 3.0,
                    monochrome: true,
                },
                egui::pos2(-320.0, 20.0),
            );
            let (flow_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::OpticalFlow {
                    gain: 10.0,
                    smoothing: 0.02,
                    threshold: 0.004,
                },
                egui::pos2(-20.0, 20.0),
            );
            let (psim_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::ParticleSim {
                    count: 100_000,
                    turbulence: 1.35,
                    damping: 0.96,
                    attractor_strength: 1.5,
                    attractor_pos: [0.5, 0.5],
                    energy: 0.6,
                    point_size: 0.006,
                },
                egui::pos2(280.0, 20.0),
            );
            snarl[psim_s].bindings.insert(
                "ax".into(),
                ParamBinding {
                    source_node_id: mouse_id,
                    channel_index: 0,
                    channel_name: "nx".into(),
                    scale: 1.0,
                    offset: 0.0,
                },
            );
            snarl[psim_s].bindings.insert(
                "ay".into(),
                ParamBinding {
                    source_node_id: mouse_id,
                    channel_index: 1,
                    channel_name: "ny".into(),
                    scale: 1.0,
                    offset: 0.0,
                },
            );
            let (out_s, _) = alloc_node(
                &mut snarl,
                &mut next_id,
                NodeKind::Out {
                    fullscreen_monitor: false,
                    share_spout_ndi: false,
                },
                egui::pos2(580.0, 20.0),
            );
            snarl.connect(OutPinId { node: noise_s, output: 0 }, InPinId { node: flow_s, input: 0 });
            snarl.connect(OutPinId { node: flow_s, output: 0 }, InPinId { node: psim_s, input: 0 });
            snarl.connect(OutPinId { node: psim_s, output: 0 }, InPinId { node: out_s, input: 0 });
        }
    }

    ProjectFile {
        version: "0.1.0".to_string(),
        next_node_id: next_id,
        snarl,
    }
}
