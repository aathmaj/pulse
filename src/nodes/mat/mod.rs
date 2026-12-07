use crate::nodes::NodeKind;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct MatData {
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub wireframe: bool,
    pub color_map_node_id: Option<u64>,
}

impl Default for MatData {
    fn default() -> Self {
        Self {
            base_color: [0.85, 0.88, 0.95, 1.0],
            metallic: 0.2,
            roughness: 0.35,
            emissive: [0.0, 0.0, 0.0],
            wireframe: false,
            color_map_node_id: None,
        }
    }
}

pub fn evaluate_mat_node(
    kind: &NodeKind,
    color_map_node_id: Option<u64>,
    resolved_params: &HashMap<String, f32>,
) -> MatData {
    let get_p = |key: &str, default: f32| -> f32 {
        resolved_params.get(key).copied().unwrap_or(default)
    };

    match kind {
        NodeKind::PbrMat {
            base_color,
            metallic,
            roughness,
            emissive,
        } => MatData {
            base_color: *base_color,
            metallic: get_p("metallic", *metallic),
            roughness: get_p("roughness", *roughness),
            emissive: *emissive,
            wireframe: false,
            color_map_node_id,
        },
        NodeKind::WireframeMat { color, shininess } => MatData {
            base_color: *color,
            metallic: 0.0,
            roughness: (1.0 / get_p("shininess", *shininess).max(1.0)).clamp(0.05, 1.0),
            emissive: [color[0] * 0.2, color[1] * 0.2, color[2] * 0.2],
            wireframe: true,
            color_map_node_id,
        },
        _ => MatData::default(),
    }
}
