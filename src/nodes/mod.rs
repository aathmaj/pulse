pub mod chop;
pub mod dat;
pub mod sop;
pub mod top;

use egui::Color32;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The four TouchDesigner-inspired operator families plus their wire colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PinFamily {
    Top,  // Texture Operator (Green)
    Chop, // Channel Operator (Blue)
    Sop,  // Surface / SDF 3D Operator (Cyan)
    Dat,  // Data & Scripting Operator (Purple)
}

impl PinFamily {
    pub fn wire_color(self) -> Color32 {
        match self {
            PinFamily::Top => Color32::from_rgb(52, 211, 153),   // Green
            PinFamily::Chop => Color32::from_rgb(56, 189, 248),  // Blue
            PinFamily::Sop => Color32::from_rgb(34, 211, 238),   // Cyan
            PinFamily::Dat => Color32::from_rgb(192, 132, 252),  // Purple
        }
    }

    pub fn header_color(self) -> Color32 {
        match self {
            PinFamily::Top => Color32::from_rgb(20, 83, 45),
            PinFamily::Chop => Color32::from_rgb(12, 74, 110),
            PinFamily::Sop => Color32::from_rgb(22, 78, 99),
            PinFamily::Dat => Color32::from_rgb(88, 28, 135),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PinFamily::Top => "TOP",
            PinFamily::Chop => "CHOP",
            PinFamily::Sop => "SOP",
            PinFamily::Dat => "DAT",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PinSpec {
    pub name: &'static str,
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
    Webcam {
        device_index: u32,
        active: bool,
    },
    CustomShader {
        wgsl_code: String,
    },
    Out {
        fullscreen_monitor: bool,
        share_spout_ndi: bool,
    },

    // --- CHOP (Channel Operators) ---
    AudioIn {
        gain: f32,
        beat_threshold: f32,
        smoothing: f32,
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
        let name = kind.default_name().to_string();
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
            NodeKind::Noise { .. }
            | NodeKind::Ramp { .. }
            | NodeKind::Transform { .. }
            | NodeKind::Composite { .. }
            | NodeKind::Displace { .. }
            | NodeKind::Level { .. }
            | NodeKind::Blur { .. }
            | NodeKind::Edge { .. }
            | NodeKind::Feedback { .. }
            | NodeKind::Webcam { .. }
            | NodeKind::CustomShader { .. }
            | NodeKind::Out { .. } => PinFamily::Top,

            NodeKind::AudioIn { .. }
            | NodeKind::Lfo { .. }
            | NodeKind::Math { .. }
            | NodeKind::Lag { .. }
            | NodeKind::ChopNoise { .. }
            | NodeKind::Midi { .. }
            | NodeKind::Osc { .. } => PinFamily::Chop,

            NodeKind::SdfPrimitive { .. }
            | NodeKind::SdfCombine { .. }
            | NodeKind::MeshGen { .. }
            | NodeKind::Camera { .. }
            | NodeKind::Light { .. }
            | NodeKind::RaymarchRender { .. } => PinFamily::Sop,

            NodeKind::Table { .. }
            | NodeKind::JsonParser { .. }
            | NodeKind::Text { .. }
            | NodeKind::RhaiScript { .. } => PinFamily::Dat,
        }
    }

    pub fn default_name(&self) -> &'static str {
        match self {
            NodeKind::Noise { .. } => "Noise TOP",
            NodeKind::Ramp { .. } => "Ramp TOP",
            NodeKind::Transform { .. } => "Transform TOP",
            NodeKind::Composite { .. } => "Composite TOP",
            NodeKind::Displace { .. } => "Displace TOP",
            NodeKind::Level { .. } => "Level TOP",
            NodeKind::Blur { .. } => "Blur TOP",
            NodeKind::Edge { .. } => "Edge TOP",
            NodeKind::Feedback { .. } => "Feedback TOP",
            NodeKind::Webcam { .. } => "Webcam In TOP",
            NodeKind::CustomShader { .. } => "Custom WGSL TOP",
            NodeKind::Out { .. } => "Out TOP",

            NodeKind::AudioIn { .. } => "Audio In CHOP",
            NodeKind::Lfo { .. } => "LFO CHOP",
            NodeKind::Math { .. } => "Math CHOP",
            NodeKind::Lag { .. } => "Lag CHOP",
            NodeKind::ChopNoise { .. } => "Noise CHOP",
            NodeKind::Midi { .. } => "MIDI In CHOP",
            NodeKind::Osc { .. } => "OSC In CHOP",

            NodeKind::SdfPrimitive { .. } => "SDF Primitive",
            NodeKind::SdfCombine { .. } => "SDF Combine",
            NodeKind::MeshGen { .. } => "Mesh Gen SOP",
            NodeKind::Camera { .. } => "Camera SOP",
            NodeKind::Light { .. } => "Light SOP",
            NodeKind::RaymarchRender { .. } => "Raymarch Render",

            NodeKind::Table { .. } => "Table DAT",
            NodeKind::JsonParser { .. } => "JSON Parser DAT",
            NodeKind::Text { .. } => "Text DAT",
            NodeKind::RhaiScript { .. } => "Rhai Script DAT",
        }
    }

    pub fn input_pins(&self) -> Vec<PinSpec> {
        match self {
            NodeKind::Noise { .. } | NodeKind::Ramp { .. } | NodeKind::Webcam { .. } => vec![],
            NodeKind::Transform { .. }
            | NodeKind::Level { .. }
            | NodeKind::Blur { .. }
            | NodeKind::Edge { .. }
            | NodeKind::Feedback { .. }
            | NodeKind::Out { .. } => vec![PinSpec {
                name: "in",
                family: PinFamily::Top,
            }],
            NodeKind::Composite { .. } => vec![
                PinSpec {
                    name: "a",
                    family: PinFamily::Top,
                },
                PinSpec {
                    name: "b",
                    family: PinFamily::Top,
                },
            ],
            NodeKind::Displace { .. } => vec![
                PinSpec {
                    name: "src",
                    family: PinFamily::Top,
                },
                PinSpec {
                    name: "disp",
                    family: PinFamily::Top,
                },
            ],
            NodeKind::CustomShader { .. } => vec![
                PinSpec {
                    name: "in0",
                    family: PinFamily::Top,
                },
                PinSpec {
                    name: "in1",
                    family: PinFamily::Top,
                },
            ],

            NodeKind::AudioIn { .. }
            | NodeKind::Lfo { .. }
            | NodeKind::ChopNoise { .. }
            | NodeKind::Midi { .. }
            | NodeKind::Osc { .. } => vec![],
            NodeKind::Math { .. } | NodeKind::Lag { .. } => vec![PinSpec {
                name: "in",
                family: PinFamily::Chop,
            }],

            NodeKind::SdfPrimitive { .. }
            | NodeKind::MeshGen { .. }
            | NodeKind::Camera { .. }
            | NodeKind::Light { .. } => vec![],
            NodeKind::SdfCombine { .. } => vec![
                PinSpec {
                    name: "a",
                    family: PinFamily::Sop,
                },
                PinSpec {
                    name: "b",
                    family: PinFamily::Sop,
                },
            ],
            NodeKind::RaymarchRender { .. } => vec![
                PinSpec {
                    name: "scene",
                    family: PinFamily::Sop,
                },
                PinSpec {
                    name: "cam",
                    family: PinFamily::Sop,
                },
                PinSpec {
                    name: "light",
                    family: PinFamily::Sop,
                },
            ],

            NodeKind::Table { .. } | NodeKind::Text { .. } => vec![],
            NodeKind::JsonParser { .. } => vec![PinSpec {
                name: "text",
                family: PinFamily::Dat,
            }],
            NodeKind::RhaiScript { .. } => vec![
                PinSpec {
                    name: "dat_in",
                    family: PinFamily::Dat,
                },
                PinSpec {
                    name: "chop_in",
                    family: PinFamily::Chop,
                },
            ],
        }
    }

    pub fn output_pins(&self) -> Vec<PinSpec> {
        match self {
            NodeKind::Noise { .. }
            | NodeKind::Ramp { .. }
            | NodeKind::Transform { .. }
            | NodeKind::Composite { .. }
            | NodeKind::Displace { .. }
            | NodeKind::Level { .. }
            | NodeKind::Blur { .. }
            | NodeKind::Edge { .. }
            | NodeKind::Feedback { .. }
            | NodeKind::Webcam { .. }
            | NodeKind::CustomShader { .. }
            | NodeKind::Out { .. } => vec![PinSpec {
                name: "out",
                family: PinFamily::Top,
            }],

            NodeKind::AudioIn { .. }
            | NodeKind::Lfo { .. }
            | NodeKind::Math { .. }
            | NodeKind::Lag { .. }
            | NodeKind::ChopNoise { .. }
            | NodeKind::Midi { .. }
            | NodeKind::Osc { .. } => vec![PinSpec {
                name: "out",
                family: PinFamily::Chop,
            }],

            NodeKind::SdfPrimitive { .. }
            | NodeKind::SdfCombine { .. }
            | NodeKind::MeshGen { .. }
            | NodeKind::Camera { .. }
            | NodeKind::Light { .. } => vec![PinSpec {
                name: "out",
                family: PinFamily::Sop,
            }],
            NodeKind::RaymarchRender { .. } => vec![PinSpec {
                name: "tex",
                family: PinFamily::Top,
            }],

            NodeKind::Table { .. } | NodeKind::JsonParser { .. } | NodeKind::Text { .. } => {
                vec![PinSpec {
                    name: "out",
                    family: PinFamily::Dat,
                }]
            }
            NodeKind::RhaiScript { .. } => vec![
                PinSpec {
                    name: "dat_out",
                    family: PinFamily::Dat,
                },
                PinSpec {
                    name: "chop_out",
                    family: PinFamily::Chop,
                },
            ],
        }
    }

    pub fn default_custom_wgsl() -> String {
        r#"// Custom Live WGSL Fragment Shader
// Uniforms: u.time, u.resolution, u.p0..u.p7, tex0, tex1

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
}
