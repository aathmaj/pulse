pub mod chop;
pub mod dat;
pub mod mat;
pub mod sop;
pub mod top;

use egui::Color32;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;

/// The six TouchDesigner operator families and their wire colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PinFamily {
    Top,  // Texture Operator (Green)
    Chop, // Channel Operator (Blue)
    Sop,  // Surface / SDF 3D Operator (Cyan)
    Mat,  // Material Operator (Pink/Magenta)
    Dat,  // Data & Scripting Operator (Purple)
    Comp, // Component / Container Operator (Gold)
}

impl PinFamily {
    pub fn wire_color(self) -> Color32 {
        match self {
            PinFamily::Top => Color32::from_rgb(52, 211, 153),   // Green
            PinFamily::Chop => Color32::from_rgb(56, 189, 248),  // Blue
            PinFamily::Sop => Color32::from_rgb(34, 211, 238),   // Cyan
            PinFamily::Mat => Color32::from_rgb(244, 114, 182),  // Magenta
            PinFamily::Dat => Color32::from_rgb(192, 132, 252),  // Purple
            PinFamily::Comp => Color32::from_rgb(251, 191, 36),  // Gold
        }
    }

    pub fn header_color(self) -> Color32 {
        match self {
            PinFamily::Top => Color32::from_rgb(20, 83, 45),
            PinFamily::Chop => Color32::from_rgb(12, 74, 110),
            PinFamily::Sop => Color32::from_rgb(22, 78, 99),
            PinFamily::Mat => Color32::from_rgb(112, 26, 72),
            PinFamily::Dat => Color32::from_rgb(88, 28, 135),
            PinFamily::Comp => Color32::from_rgb(113, 63, 18),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PinFamily::Top => "TOP",
            PinFamily::Chop => "CHOP",
            PinFamily::Sop => "SOP",
            PinFamily::Mat => "MAT",
            PinFamily::Dat => "DAT",
            PinFamily::Comp => "COMP",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PinSpec {
    pub name: Cow<'static, str>,
    pub family: PinFamily,
}

/// A drag-and-drop modulation binding from a CHOP node channel to a target parameter.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParamBinding {
    pub source_node_id: u64,
    pub channel_index: usize,
    pub channel_name: String,
    pub scale: f32,
    pub offset: f32,
}

impl Default for ParamBinding {
    fn default() -> Self {
        Self {
            source_node_id: 0,
            channel_index: 0,
            channel_name: "chan0".to_string(),
            scale: 1.0,
            offset: 0.0,
        }
    }
}

/// Payload carried during egui drag-and-drop from a CHOP channel onto a parameter slider.
#[derive(Debug, Clone)]
pub struct ChopDragPayload {
    pub source_node_id: u64,
    pub channel_index: usize,
    pub channel_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    Over,
    Add,
    Multiply,
    Screen,
    Difference,
    Sub,
}

impl BlendMode {
    pub fn as_u32(self) -> u32 {
        match self {
            BlendMode::Over => 0,
            BlendMode::Add => 1,
            BlendMode::Multiply => 2,
            BlendMode::Screen => 3,
            BlendMode::Difference => 4,
            BlendMode::Sub => 5,
        }
    }

    pub const ALL: [BlendMode; 6] = [
        BlendMode::Over,
        BlendMode::Add,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Difference,
        BlendMode::Sub,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BlendMode::Over => "Over",
            BlendMode::Add => "Add",
            BlendMode::Multiply => "Multiply",
            BlendMode::Screen => "Screen",
            BlendMode::Difference => "Difference",
            BlendMode::Sub => "Subtract",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Saw,
    Square,
    Pulse,
}

impl LfoWaveform {
    pub const ALL: [LfoWaveform; 5] = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::Saw,
        LfoWaveform::Square,
        LfoWaveform::Pulse,
    ];
    pub fn name(self) -> &'static str {
        match self {
            LfoWaveform::Sine => "Sine",
            LfoWaveform::Triangle => "Triangle",
            LfoWaveform::Saw => "Saw",
            LfoWaveform::Square => "Square",
            LfoWaveform::Pulse => "Pulse",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MathOp {
    Add,
    Multiply,
    Abs,
    Remap,
    Clamp01,
    Sin,
}

impl MathOp {
    pub const ALL: [MathOp; 6] = [
        MathOp::Add,
        MathOp::Multiply,
        MathOp::Abs,
        MathOp::Remap,
        MathOp::Clamp01,
        MathOp::Sin,
    ];
    pub fn name(self) -> &'static str {
        match self {
            MathOp::Add => "Add",
            MathOp::Multiply => "Multiply",
            MathOp::Abs => "Abs",
            MathOp::Remap => "Remap",
            MathOp::Clamp01 => "Clamp [0,1]",
            MathOp::Sin => "Sin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SdfShape {
    Sphere,
    Box,
    Torus,
    Octahedron,
}

impl SdfShape {
    pub const ALL: [SdfShape; 4] = [
        SdfShape::Sphere,
        SdfShape::Box,
        SdfShape::Torus,
        SdfShape::Octahedron,
    ];
    pub fn as_u32(self) -> u32 {
        match self {
            SdfShape::Sphere => 0,
            SdfShape::Box => 1,
            SdfShape::Torus => 2,
            SdfShape::Octahedron => 3,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            SdfShape::Sphere => "Sphere",
            SdfShape::Box => "Box",
            SdfShape::Torus => "Torus",
            SdfShape::Octahedron => "Octahedron",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SdfCombineOp {
    Union,
    SmoothUnion,
    Subtract,
    Intersect,
}

impl SdfCombineOp {
    pub const ALL: [SdfCombineOp; 4] = [
        SdfCombineOp::Union,
        SdfCombineOp::SmoothUnion,
        SdfCombineOp::Subtract,
        SdfCombineOp::Intersect,
    ];
    pub fn name(self) -> &'static str {
        match self {
            SdfCombineOp::Union => "Union",
            SdfCombineOp::SmoothUnion => "Smooth Union",
            SdfCombineOp::Subtract => "Subtract",
            SdfCombineOp::Intersect => "Intersect",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NodeKind {
    // --- TOP (Texture Operators) ---
    ConstantTop {
        color: [f32; 4],
    },
    CircleTop {
        center: [f32; 2],
        radius: f32,
        softness: f32,
        fill: [f32; 4],
        bg: [f32; 4],
    },
    TextTop {
        text: String,
        scale: f32,
        pos: [f32; 2],
        color: [f32; 4],
    },
    MovieFileIn {
        path: String,
    },
    MovieFileOut {
        output_dir: String,
        recording: bool,
        max_fps: u32,
    },
    Noise {
        scale: f32,
        speed: f32,
        octaves: u32,
        seed: f32,
        monochrome: bool,
    },
    Ramp {
        angle: f32,
        phase: f32,
        color_a: [f32; 4],
        color_b: [f32; 4],
    },
    Transform {
        translate: [f32; 2],
        rotate_deg: f32,
        scale: [f32; 2],
    },
    Composite {
        mode: BlendMode,
        opacity: f32,
    },
    Displace {
        strength: [f32; 2],
        midpoint: f32,
    },
    Level {
        brightness: f32,
        contrast: f32,
        gamma: f32,
        saturation: f32,
    },
    HsvAdjust {
        hue_shift: f32,
        saturation: f32,
        value: f32,
    },
    ChromaKey {
        key_color: [f32; 3],
        tolerance: f32,
        softness: f32,
    },
    LookupTop {
        strength: f32,
    },
    MirrorTop {
        segments: u32,
        angle_deg: f32,
        zoom: f32,
    },
    BlobTrack {
        threshold: f32,
        box_scale: f32,
        bg_mix: f32,
    },
    CrtGlitch {
        rgb_split: f32,
        glitch: f32,
        scanlines: f32,
        curvature: f32,
    },
    AsciiHalftone {
        density: f32,
        contrast: f32,
        monochrome: bool,
    },
    CurlParticles {
        speed: f32,
        turbulence: f32,
        particle_size: f32,
        energy: f32,
    },
    FeatureTrack {
        threshold: f32,
        density: f32,
        show_lines: bool,
        bg_mix: f32,
    },
    QuadWarp {
        tl: [f32; 2],
        tr: [f32; 2],
        br: [f32; 2],
        bl: [f32; 2],
    },
    SlitScan {
        speed: f32,
        slices: f32,
        stretch: f32,
        rgb_disp: f32,
    },
    ReactionFluid {
        swirl: f32,
        dispersion: f32,
        contrast: f32,
        speed: f32,
    },
    Constellation {
        bg_mix: f32,
        spread: f32,
        web_alpha: f32,
        hand_a: [f32; 2],
        hand_b: [f32; 2],
    },
    ParticleSim {
        count: u32,
        turbulence: f32,
        damping: f32,
        attractor_strength: f32,
        attractor_pos: [f32; 2],
        energy: f32,
        point_size: f32,
    },
    OpticalFlow {
        gain: f32,
        smoothing: f32,
        threshold: f32,
    },
    AddonTop {
        op_id: String,
        label: String,
        wgsl_code: String,
        params: Vec<(String, f32, f32, f32)>, // (name, val, min, max)
    },
    Blur {
        radius: f32,
        passes: u32,
    },
    Edge {
        strength: f32,
        threshold: f32,
    },
    Feedback {
        decay: f32,
        reset: bool,
    },
    CacheTop {
        max_frames: u32,
        delay_frames: u32,
    },
    Webcam {
        device_index: u32,
        active: bool,
    },
    CustomShader {
        wgsl_code: String,
    },
    ComputeShader {
        wgsl_code: String,
    },
    RenderTop {
        ambient: f32,
        exposure: f32,
    },
    Out {
        fullscreen_monitor: bool,
        share_spout_ndi: bool,
    },

    // --- CHOP (Channel Operators) ---
    ConstantChop {
        channels: Vec<(String, f32)>,
    },
    AudioIn {
        gain: f32,
        beat_threshold: f32,
        smoothing: f32,
    },
    AudioOutChop {
        enabled: bool,
        base_freq: f32,
        gain: f32,
    },
    Lfo {
        waveform: LfoWaveform,
        frequency: f32,
        amplitude: f32,
        offset: f32,
        phase: f32,
    },
    Math {
        op: MathOp,
        value: f32,
        in_min: f32,
        in_max: f32,
        out_min: f32,
        out_max: f32,
    },
    Lag {
        attack: f32,
        release: f32,
    },
    TriggerChop {
        threshold: f32,
        attack: f32,
        decay: f32,
        sustain: f32,
        release: f32,
        manual_trigger: bool,
    },
    SpeedChop {
        rate: f32,
        reset: bool,
    },
    TrailChop {
        length: u32,
    },
    TimelineChop {
        bpm: f32,
    },
    MouseChop,
    HandTrackChop {
        animate: bool,
        speed: f32,
    },
    MergeChop,
    ChopNoise {
        frequency: f32,
        amplitude: f32,
        seed: f32,
    },
    Midi {
        channel_filter: i32,
        cc_number: u8,
    },
    Osc {
        port: u16,
        address: String,
    },

    // --- SOP / SDF (3D Geometry & Raymarching) ---
    GridSop {
        size: [f32; 2],
        rows: u32,
        cols: u32,
    },
    SphereSop {
        radius: f32,
        rings: u32,
        segments: u32,
    },
    BoxSop {
        size: [f32; 3],
    },
    TorusSop {
        major_radius: f32,
        minor_radius: f32,
        rings: u32,
        segments: u32,
    },
    TransformSop {
        translate: [f32; 3],
        rotate_deg: [f32; 3],
        scale: [f32; 3],
    },
    NoiseSop {
        amplitude: f32,
        frequency: f32,
        speed: f32,
    },
    MergeSop,
    CopySop {
        count: u32,
        radius: f32,
        height_step: f32,
        twist_deg: f32,
    },
    SdfPrimitive {
        shape: SdfShape,
        position: [f32; 3],
        size: [f32; 3],
        color: [f32; 3],
    },
    SdfCombine {
        op: SdfCombineOp,
        smooth_k: f32,
    },
    MeshGen {
        subdivisions: u32,
        radius: f32,
        twist: f32,
        instance_count: u32,
    },
    Camera {
        position: [f32; 3],
        target: [f32; 3],
        fov_deg: f32,
    },
    Light {
        direction: [f32; 3],
        color: [f32; 3],
        intensity: f32,
    },
    RaymarchRender {
        max_steps: u32,
        ambient: f32,
        glow: f32,
    },

    // --- MAT (Materials) ---
    PbrMat {
        base_color: [f32; 4],
        metallic: f32,
        roughness: f32,
        emissive: [f32; 3],
    },
    WireframeMat {
        color: [f32; 4],
        shininess: f32,
    },

    // --- DAT (Data & Scripting) ---
    Table {
        rows: Vec<Vec<String>>,
    },
    JsonParser {
        raw_json: String,
        query_key: String,
    },
    Text {
        content: String,
    },
    RhaiScript {
        script: String,
    },
    ExecuteDat {
        script: String,
        on_beat: bool,
    },
    EvaluateDat {
        expression: String,
    },

    // --- COMP (Components & Containers) ---
    GeometryComp {
        translate: [f32; 3],
        rotate_deg: [f32; 3],
        scale: [f32; 3],
    },
    WindowComp {
        title: String,
        borderless: bool,
        perform_mode: bool,
    },
    BaseComp {
        label: String,
        notes: String,
        #[serde(default = "default_subnetwork")]
        subnetwork: Box<egui_snarl::Snarl<NodeData>>,
    },

    // --- Sub-Network Port Operators (used inside BaseComp) ---
    InTop {
        port_index: usize,
        label: String,
    },
    OutTop {
        port_index: usize,
        label: String,
    },
    InChop {
        port_index: usize,
        label: String,
    },
    OutChop {
        port_index: usize,
        label: String,
    },
    InSop {
        port_index: usize,
        label: String,
    },
    OutSop {
        port_index: usize,
        label: String,
    },
}

fn default_subnetwork() -> Box<egui_snarl::Snarl<NodeData>> {
    Box::new(egui_snarl::Snarl::new())
}

/// Complete serializable state of a node in the graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeData {
    pub id: u64,
    pub name: String,
    pub kind: NodeKind,
    pub bypass: bool,
    pub resolution: [u32; 2],
    pub bindings: HashMap<String, ParamBinding>,
}

impl NodeData {
    pub fn new(id: u64, kind: NodeKind) -> Self {
        let name = match &kind {
            NodeKind::AddonTop { label, .. } => label.clone(),
            _ => kind.default_name().to_string(),
        };
        Self {
            id,
            name,
            kind,
            bypass: false,
            resolution: [1280, 720],
            bindings: HashMap::new(),
        }
    }

    pub fn family(&self) -> PinFamily {
        self.kind.family()
    }

    pub fn input_pins(&self) -> Vec<PinSpec> {
        self.kind.input_pins()
    }

    pub fn output_pins(&self) -> Vec<PinSpec> {
        self.kind.output_pins()
    }
}

impl NodeKind {
    pub fn family(&self) -> PinFamily {
        match self {
            NodeKind::ConstantTop { .. }
            | NodeKind::CircleTop { .. }
            | NodeKind::TextTop { .. }
            | NodeKind::MovieFileIn { .. }
            | NodeKind::MovieFileOut { .. }
            | NodeKind::Noise { .. }
            | NodeKind::Ramp { .. }
            | NodeKind::Transform { .. }
            | NodeKind::Composite { .. }
            | NodeKind::Displace { .. }
            | NodeKind::Level { .. }
            | NodeKind::HsvAdjust { .. }
            | NodeKind::ChromaKey { .. }
            | NodeKind::LookupTop { .. }
            | NodeKind::MirrorTop { .. }
            | NodeKind::BlobTrack { .. }
            | NodeKind::CrtGlitch { .. }
            | NodeKind::AsciiHalftone { .. }
            | NodeKind::CurlParticles { .. }
            | NodeKind::FeatureTrack { .. }
            | NodeKind::QuadWarp { .. }
            | NodeKind::SlitScan { .. }
            | NodeKind::ReactionFluid { .. }
            | NodeKind::Constellation { .. }
            | NodeKind::ParticleSim { .. }
            | NodeKind::OpticalFlow { .. }
            | NodeKind::AddonTop { .. }
            | NodeKind::Blur { .. }
            | NodeKind::Edge { .. }
            | NodeKind::Feedback { .. }
            | NodeKind::CacheTop { .. }
            | NodeKind::Webcam { .. }
            | NodeKind::CustomShader { .. }
            | NodeKind::ComputeShader { .. }
            | NodeKind::RenderTop { .. }
            | NodeKind::Out { .. }
            | NodeKind::InTop { .. }
            | NodeKind::OutTop { .. } => PinFamily::Top,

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
            | NodeKind::Osc { .. }
            | NodeKind::InChop { .. }
            | NodeKind::OutChop { .. } => PinFamily::Chop,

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
            | NodeKind::Light { .. }
            | NodeKind::RaymarchRender { .. }
            | NodeKind::InSop { .. }
            | NodeKind::OutSop { .. } => PinFamily::Sop,

            NodeKind::PbrMat { .. } | NodeKind::WireframeMat { .. } => PinFamily::Mat,

            NodeKind::Table { .. }
            | NodeKind::JsonParser { .. }
            | NodeKind::Text { .. }
            | NodeKind::RhaiScript { .. }
            | NodeKind::ExecuteDat { .. }
            | NodeKind::EvaluateDat { .. } => PinFamily::Dat,

            NodeKind::GeometryComp { .. }
            | NodeKind::WindowComp { .. }
            | NodeKind::BaseComp { .. } => PinFamily::Comp,
        }
    }

    pub fn default_name(&self) -> &'static str {
        match self {
            NodeKind::ConstantTop { .. } => "Constant TOP",
            NodeKind::CircleTop { .. } => "Circle TOP",
            NodeKind::TextTop { .. } => "Text TOP",
            NodeKind::MovieFileIn { .. } => "Movie/Image In TOP",
            NodeKind::MovieFileOut { .. } => "Movie/Seq Out TOP",
            NodeKind::Noise { .. } => "Noise TOP",
            NodeKind::Ramp { .. } => "Ramp TOP",
            NodeKind::Transform { .. } => "Transform TOP",
            NodeKind::Composite { .. } => "Composite TOP",
            NodeKind::Displace { .. } => "Displace TOP",
            NodeKind::Level { .. } => "Level TOP",
            NodeKind::HsvAdjust { .. } => "HSV Adjust TOP",
            NodeKind::ChromaKey { .. } => "Chroma Key TOP",
            NodeKind::LookupTop { .. } => "Lookup LUT TOP",
            NodeKind::MirrorTop { .. } => "Kaleidoscope TOP",
            NodeKind::BlobTrack { .. } => "Blob Track TOP",
            NodeKind::CrtGlitch { .. } => "CRT / Glitch TOP",
            NodeKind::AsciiHalftone { .. } => "ASCII / Halftone TOP",
            NodeKind::CurlParticles { .. } => "Curl Particles TOP",
            NodeKind::FeatureTrack { .. } => "Feature ID Track TOP",
            NodeKind::QuadWarp { .. } => "Quad Warp / CornerPin TOP",
            NodeKind::SlitScan { .. } => "Slit-Scan TOP",
            NodeKind::ReactionFluid { .. } => "Chromatic Fluid TOP",
            NodeKind::Constellation { .. } => "Hand Constellation TOP",
            NodeKind::ParticleSim { .. } => "Particle Sim (Compute) TOP",
            NodeKind::OpticalFlow { .. } => "Optical Flow (Compute) TOP",
            NodeKind::AddonTop { .. } => "Addon TOP",
            NodeKind::Blur { .. } => "Blur TOP",
            NodeKind::Edge { .. } => "Edge TOP",
            NodeKind::Feedback { .. } => "Feedback TOP",
            NodeKind::CacheTop { .. } => "Cache/Delay TOP",
            NodeKind::Webcam { .. } => "Webcam In TOP",
            NodeKind::CustomShader { .. } => "Custom WGSL TOP",
            NodeKind::ComputeShader { .. } => "Compute WGSL TOP",
            NodeKind::RenderTop { .. } => "Render 3D TOP",
            NodeKind::Out { .. } => "Out TOP",

            NodeKind::ConstantChop { .. } => "Constant CHOP",
            NodeKind::AudioIn { .. } => "Audio In CHOP",
            NodeKind::AudioOutChop { .. } => "Audio Out CHOP",
            NodeKind::Lfo { .. } => "LFO CHOP",
            NodeKind::Math { .. } => "Math CHOP",
            NodeKind::Lag { .. } => "Lag CHOP",
            NodeKind::TriggerChop { .. } => "Trigger ADSR CHOP",
            NodeKind::SpeedChop { .. } => "Speed CHOP",
            NodeKind::TrailChop { .. } => "Trail Scope CHOP",
            NodeKind::TimelineChop { .. } => "Timeline CHOP",
            NodeKind::MouseChop => "Mouse CHOP",
            NodeKind::HandTrackChop { .. } => "Hand Track CHOP",
            NodeKind::MergeChop => "Merge CHOP",
            NodeKind::ChopNoise { .. } => "Noise CHOP",
            NodeKind::Midi { .. } => "MIDI In CHOP",
            NodeKind::Osc { .. } => "OSC In CHOP",

            NodeKind::GridSop { .. } => "Grid SOP",
            NodeKind::SphereSop { .. } => "Sphere SOP",
            NodeKind::BoxSop { .. } => "Box SOP",
            NodeKind::TorusSop { .. } => "Torus SOP",
            NodeKind::TransformSop { .. } => "Transform SOP",
            NodeKind::NoiseSop { .. } => "Noise SOP",
            NodeKind::MergeSop => "Merge SOP",
            NodeKind::CopySop { .. } => "Copy / Instance SOP",
            NodeKind::SdfPrimitive { .. } => "SDF Primitive",
            NodeKind::SdfCombine { .. } => "SDF Combine",
            NodeKind::MeshGen { .. } => "Mesh Gen SOP",
            NodeKind::Camera { .. } => "Camera SOP",
            NodeKind::Light { .. } => "Light SOP",
            NodeKind::RaymarchRender { .. } => "Raymarch Render",

            NodeKind::PbrMat { .. } => "PBR MAT",
            NodeKind::WireframeMat { .. } => "Phong MAT",

            NodeKind::Table { .. } => "Table DAT",
            NodeKind::JsonParser { .. } => "JSON Parser DAT",
            NodeKind::Text { .. } => "Text DAT",
            NodeKind::RhaiScript { .. } => "Rhai Script DAT",
            NodeKind::ExecuteDat { .. } => "Execute DAT",
            NodeKind::EvaluateDat { .. } => "Evaluate DAT",

            NodeKind::GeometryComp { .. } => "Geometry COMP",
            NodeKind::WindowComp { .. } => "Window Perform COMP",
            NodeKind::BaseComp { .. } => "Base COMP",
            NodeKind::InTop { .. } => "In TOP",
            NodeKind::OutTop { .. } => "Out Port TOP",
            NodeKind::InChop { .. } => "In CHOP",
            NodeKind::OutChop { .. } => "Out Port CHOP",
            NodeKind::InSop { .. } => "In SOP",
            NodeKind::OutSop { .. } => "Out Port SOP",
        }
    }
}

fn pin(name: &'static str, family: PinFamily) -> PinSpec {
    PinSpec {
        name: Cow::Borrowed(name),
        family,
    }
}

/// Returns sorted `(node_uid, port_index, PinSpec)` for all `In*` port nodes in a `BaseComp` subnetwork.
pub fn base_comp_input_ports(subnetwork: &egui_snarl::Snarl<NodeData>) -> Vec<(u64, usize, PinSpec)> {
    let mut ports: Vec<(usize, u64, PinSpec)> = subnetwork
        .node_ids()
        .filter_map(|(_, n)| match &n.kind {
            NodeKind::InTop { port_index, label } => Some((
                *port_index,
                n.id,
                PinSpec {
                    name: Cow::Owned(label.clone()),
                    family: PinFamily::Top,
                },
            )),
            NodeKind::InChop { port_index, label } => Some((
                *port_index,
                n.id,
                PinSpec {
                    name: Cow::Owned(label.clone()),
                    family: PinFamily::Chop,
                },
            )),
            NodeKind::InSop { port_index, label } => Some((
                *port_index,
                n.id,
                PinSpec {
                    name: Cow::Owned(label.clone()),
                    family: PinFamily::Sop,
                },
            )),
            _ => None,
        })
        .collect();
    ports.sort_by_key(|(idx, id, _)| (*idx, *id));
    ports
        .into_iter()
        .map(|(idx, id, spec)| (id, idx, spec))
        .collect()
}

/// Returns sorted `(node_uid, port_index, PinSpec)` for all `Out*` port nodes in a `BaseComp` subnetwork.
pub fn base_comp_output_ports(subnetwork: &egui_snarl::Snarl<NodeData>) -> Vec<(u64, usize, PinSpec)> {
    let mut ports: Vec<(usize, u64, PinSpec)> = subnetwork
        .node_ids()
        .filter_map(|(_, n)| match &n.kind {
            NodeKind::OutTop { port_index, label } => Some((
                *port_index,
                n.id,
                PinSpec {
                    name: Cow::Owned(label.clone()),
                    family: PinFamily::Top,
                },
            )),
            NodeKind::OutChop { port_index, label } => Some((
                *port_index,
                n.id,
                PinSpec {
                    name: Cow::Owned(label.clone()),
                    family: PinFamily::Chop,
                },
            )),
            NodeKind::OutSop { port_index, label } => Some((
                *port_index,
                n.id,
                PinSpec {
                    name: Cow::Owned(label.clone()),
                    family: PinFamily::Sop,
                },
            )),
            _ => None,
        })
        .collect();
    ports.sort_by_key(|(idx, id, _)| (*idx, *id));
    ports
        .into_iter()
        .map(|(idx, id, spec)| (id, idx, spec))
        .collect()
}

impl NodeKind {
    pub fn input_pins(&self) -> Vec<PinSpec> {
        match self {
            NodeKind::ConstantTop { .. }
            | NodeKind::CircleTop { .. }
            | NodeKind::TextTop { .. }
            | NodeKind::MovieFileIn { .. }
            | NodeKind::MovieFileOut { .. }
            | NodeKind::Noise { .. }
            | NodeKind::Ramp { .. }
            | NodeKind::CurlParticles { .. }
            | NodeKind::ReactionFluid { .. }
            | NodeKind::Webcam { .. }
            | NodeKind::InTop { .. } => vec![],

            NodeKind::Transform { .. }
            | NodeKind::Level { .. }
            | NodeKind::HsvAdjust { .. }
            | NodeKind::ChromaKey { .. }
            | NodeKind::MirrorTop { .. }
            | NodeKind::BlobTrack { .. }
            | NodeKind::FeatureTrack { .. }
            | NodeKind::SlitScan { .. }
            | NodeKind::Constellation { .. }
            | NodeKind::ParticleSim { .. }
            | NodeKind::OpticalFlow { .. }
            | NodeKind::CrtGlitch { .. }
            | NodeKind::AsciiHalftone { .. }
            | NodeKind::Blur { .. }
            | NodeKind::Edge { .. }
            | NodeKind::Feedback { .. }
            | NodeKind::CacheTop { .. }
            | NodeKind::Out { .. }
            | NodeKind::OutTop { .. } => vec![pin("in", PinFamily::Top)],

            NodeKind::Composite { .. } | NodeKind::LookupTop { .. } | NodeKind::QuadWarp { .. } => vec![
                pin("a", PinFamily::Top),
                pin("b", PinFamily::Top),
            ],
            NodeKind::Displace { .. } => vec![
                pin("src", PinFamily::Top),
                pin("disp", PinFamily::Top),
            ],
            NodeKind::CustomShader { .. }
            | NodeKind::ComputeShader { .. }
            | NodeKind::AddonTop { .. } => vec![
                pin("in0", PinFamily::Top),
                pin("in1", PinFamily::Top),
            ],
            NodeKind::RenderTop { .. } => vec![
                pin("geo", PinFamily::Comp),
                pin("cam", PinFamily::Sop),
                pin("light", PinFamily::Sop),
            ],

            // CHOPs
            NodeKind::ConstantChop { .. }
            | NodeKind::AudioIn { .. }
            | NodeKind::AudioOutChop { .. }
            | NodeKind::Lfo { .. }
            | NodeKind::ChopNoise { .. }
            | NodeKind::TimelineChop { .. }
            | NodeKind::MouseChop
            | NodeKind::HandTrackChop { .. }
            | NodeKind::Midi { .. }
            | NodeKind::Osc { .. }
            | NodeKind::InChop { .. } => vec![],
            NodeKind::Math { .. }
            | NodeKind::Lag { .. }
            | NodeKind::TriggerChop { .. }
            | NodeKind::SpeedChop { .. }
            | NodeKind::TrailChop { .. }
            | NodeKind::OutChop { .. } => vec![pin("in", PinFamily::Chop)],
            NodeKind::MergeChop => vec![
                pin("a", PinFamily::Chop),
                pin("b", PinFamily::Chop),
            ],

            // SOPs
            NodeKind::GridSop { .. }
            | NodeKind::SphereSop { .. }
            | NodeKind::BoxSop { .. }
            | NodeKind::TorusSop { .. }
            | NodeKind::SdfPrimitive { .. }
            | NodeKind::MeshGen { .. }
            | NodeKind::Camera { .. }
            | NodeKind::Light { .. }
            | NodeKind::InSop { .. } => vec![],
            NodeKind::TransformSop { .. }
            | NodeKind::NoiseSop { .. }
            | NodeKind::CopySop { .. }
            | NodeKind::OutSop { .. } => vec![pin("in", PinFamily::Sop)],
            NodeKind::MergeSop | NodeKind::SdfCombine { .. } => vec![
                pin("a", PinFamily::Sop),
                pin("b", PinFamily::Sop),
            ],
            NodeKind::RaymarchRender { .. } => vec![
                pin("scene", PinFamily::Sop),
                pin("cam", PinFamily::Sop),
                pin("light", PinFamily::Sop),
            ],

            // MATs
            NodeKind::PbrMat { .. } | NodeKind::WireframeMat { .. } => {
                vec![pin("color_map", PinFamily::Top)]
            }

            // DATs
            NodeKind::Table { .. } | NodeKind::Text { .. } => vec![],
            NodeKind::JsonParser { .. } | NodeKind::EvaluateDat { .. } => {
                vec![pin("dat", PinFamily::Dat)]
            }
            NodeKind::RhaiScript { .. } | NodeKind::ExecuteDat { .. } => vec![
                pin("dat_in", PinFamily::Dat),
                pin("chop_in", PinFamily::Chop),
            ],

            // COMPs
            NodeKind::GeometryComp { .. } => vec![
                pin("sop", PinFamily::Sop),
                pin("mat", PinFamily::Mat),
            ],
            NodeKind::WindowComp { .. } => vec![pin("top", PinFamily::Top)],
            NodeKind::BaseComp { subnetwork, .. } => base_comp_input_ports(subnetwork)
                .into_iter()
                .map(|(_, _, spec)| spec)
                .collect(),
        }
    }

    pub fn output_pins(&self) -> Vec<PinSpec> {
        match self {
            NodeKind::ConstantTop { .. }
            | NodeKind::CircleTop { .. }
            | NodeKind::TextTop { .. }
            | NodeKind::MovieFileIn { .. }
            | NodeKind::MovieFileOut { .. }
            | NodeKind::Noise { .. }
            | NodeKind::Ramp { .. }
            | NodeKind::Transform { .. }
            | NodeKind::Composite { .. }
            | NodeKind::Displace { .. }
            | NodeKind::Level { .. }
            | NodeKind::HsvAdjust { .. }
            | NodeKind::ChromaKey { .. }
            | NodeKind::LookupTop { .. }
            | NodeKind::MirrorTop { .. }
            | NodeKind::BlobTrack { .. }
            | NodeKind::CrtGlitch { .. }
            | NodeKind::AsciiHalftone { .. }
            | NodeKind::CurlParticles { .. }
            | NodeKind::FeatureTrack { .. }
            | NodeKind::QuadWarp { .. }
            | NodeKind::SlitScan { .. }
            | NodeKind::ReactionFluid { .. }
            | NodeKind::Constellation { .. }
            | NodeKind::ParticleSim { .. }
            | NodeKind::OpticalFlow { .. }
            | NodeKind::AddonTop { .. }
            | NodeKind::Blur { .. }
            | NodeKind::Edge { .. }
            | NodeKind::Feedback { .. }
            | NodeKind::CacheTop { .. }
            | NodeKind::Webcam { .. }
            | NodeKind::CustomShader { .. }
            | NodeKind::ComputeShader { .. }
            | NodeKind::RenderTop { .. }
            | NodeKind::Out { .. }
            | NodeKind::InTop { .. } => vec![pin("out", PinFamily::Top)],

            NodeKind::OutTop { .. }
            | NodeKind::OutChop { .. }
            | NodeKind::OutSop { .. } => vec![],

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
            | NodeKind::Osc { .. }
            | NodeKind::InChop { .. } => vec![pin("out", PinFamily::Chop)],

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
            | NodeKind::Light { .. }
            | NodeKind::InSop { .. } => vec![pin("out", PinFamily::Sop)],
            NodeKind::RaymarchRender { .. } => vec![pin("tex", PinFamily::Top)],

            NodeKind::PbrMat { .. } | NodeKind::WireframeMat { .. } => {
                vec![pin("mat", PinFamily::Mat)]
            }

            NodeKind::Table { .. }
            | NodeKind::JsonParser { .. }
            | NodeKind::Text { .. }
            | NodeKind::EvaluateDat { .. } => vec![pin("out", PinFamily::Dat)],
            NodeKind::RhaiScript { .. } | NodeKind::ExecuteDat { .. } => vec![
                pin("dat_out", PinFamily::Dat),
                pin("chop_out", PinFamily::Chop),
            ],

            NodeKind::GeometryComp { .. } | NodeKind::WindowComp { .. } => {
                vec![pin("comp", PinFamily::Comp)]
            }
            NodeKind::BaseComp { subnetwork, .. } => base_comp_output_ports(subnetwork)
                .into_iter()
                .map(|(_, _, spec)| spec)
                .collect(),
        }
    }

    pub fn default_custom_wgsl() -> String {
        r#"// Custom Live WGSL Fragment Shader
// Uniforms: u.time, u.resolution, u.p0..u.p2, tex0, tex1

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let base = textureSample(tex0, samp, uv);
    let wave = 0.5 + 0.5 * sin(uv.x * 12.0 + u.time * 2.0 + cos(uv.y * 8.0 - u.time));
    let accent = vec3<f32>(wave, 0.4 + 0.4 * sin(u.time), 1.0 - wave);
    let col = mix(accent, base.rgb, step(0.01, dot(base.rgb, vec3<f32>(1.0))));
    return vec4<f32>(col, 1.0);
}
"#
        .to_string()
    }

    pub fn default_compute_wgsl() -> String {
        r#"// Custom Live WGSL Compute Shader
// Writes directly to storage texture `out_tex` (rgba16float)

@compute @workgroup_size(8, 8, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = vec2<u32>(u.resolution);
    if (gid.x >= dims.x || gid.y >= dims.y) { return; }
    let uv = vec2<f32>(gid.xy) / max(u.resolution, vec2<f32>(1.0));
    let p = (uv - 0.5) * 4.0;
    let r = length(p);
    let a = atan2(p.y, p.x);
    let ring = 0.5 + 0.5 * sin(r * 8.0 - u.time * 3.0 + sin(a * 5.0 + u.time));
    let col = vec3<f32>(ring * 0.3, ring * 0.85, 0.6 + 0.4 * cos(r * 4.0 - u.time));
    textureStore(out_tex, vec2<i32>(gid.xy), vec4<f32>(col, 1.0));
}
"#
        .to_string()
    }
}
