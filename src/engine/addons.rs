use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AddonOpKind {
    TopFragment,
    TopCompute,
    ChopRhai,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddonParamSpec {
    pub name: String,
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddonOperatorDef {
    pub op_id: String,
    pub label: String,
    pub kind: AddonOpKind,
    pub code: String,
    pub params: Vec<AddonParamSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddonManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub operators: Vec<AddonOperatorDef>,
}

/// Native Rust Addon trait: implement this in Rust to register custom GPU/CHOP operators directly.
pub trait PulseAddon: Send + Sync {
    fn manifest(&self) -> AddonManifest;
}

/// Example built-in native Rust addon demonstrating `PulseAddon`.
pub struct PulseCyberPackAddon;

impl PulseAddon for PulseCyberPackAddon {
    fn manifest(&self) -> AddonManifest {
        AddonManifest {
            id: "pulse.cyber_pack".into(),
            name: "Cyber Pack (Native Rust Addon)".into(),
            version: "1.0.0".into(),
            author: "Pulse Core".into(),
            description: "Native Rust addon providing VHS Phosphor Bloom & Audio Ring".into(),
            operators: vec![
                AddonOperatorDef {
                    op_id: "cyber.phosphor_ring".into(),
                    label: "Phosphor Audio Ring (Addon)".into(),
                    kind: AddonOpKind::TopFragment,
                    code: r#"@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let base = textureSample(tex0, samp, uv);
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
    let r = length(p);
    let a = atan2(p.y, p.x);
    let rad = max(u.p0.x, 0.05) + 0.04 * sin(a * 8.0 + u.time * 4.0);
    let ring = exp(-abs(r - rad) * max(u.p0.y, 4.0));
    let glow = vec3<f32>(0.15, 0.9, 1.0) * ring;
    return vec4<f32>(base.rgb + glow, 1.0);
}"#
                    .into(),
                    params: vec![
                        AddonParamSpec {
                            name: "radius".into(),
                            default: 0.32,
                            min: 0.05,
                            max: 0.9,
                        },
                        AddonParamSpec {
                            name: "sharpness".into(),
                            default: 24.0,
                            min: 4.0,
                            max: 64.0,
                        },
                    ],
                },
            ],
        }
    }
}

pub struct AddonRegistry {
    pub addons: Vec<AddonManifest>,
    pub operators: HashMap<String, AddonOperatorDef>,
    pub last_status: String,
}

impl AddonRegistry {
    pub fn new() -> Self {
        let mut reg = Self {
            addons: Vec::new(),
            operators: HashMap::new(),
            last_status: String::new(),
        };
        reg.register_native(&PulseCyberPackAddon);
        reg.scan_dir(Path::new("addons"));
        reg
    }

    pub fn register_native(&mut self, addon: &dyn PulseAddon) {
        let m = addon.manifest();
        self.register_manifest(m);
    }

    pub fn register_manifest(&mut self, manifest: AddonManifest) {
        for op in &manifest.operators {
            self.operators.insert(op.op_id.clone(), op.clone());
        }
        self.addons.retain(|a| a.id != manifest.id);
        self.addons.push(manifest);
    }

    pub fn scan_dir(&mut self, dir: &Path) {
        if !dir.exists() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut loaded = 0usize;
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        if let Ok(manifest) = serde_json::from_str::<AddonManifest>(&raw) {
                            self.register_manifest(manifest);
                            loaded += 1;
                        }
                    }
                }
            }
        }
        self.last_status = format!("{} addons ({} ops), {} from disk", self.addons.len(), self.operators.len(), loaded);
    }

    pub fn save_addon_to_dir(&mut self, dir: &Path, manifest: AddonManifest) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let filename = format!("{}.json", manifest.id.replace('.', "_"));
        let path = dir.join(filename);
        let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())?;
        self.register_manifest(manifest);
        Ok(())
    }
}

/// Converts common GLSL / Shadertoy fragment snippets into Pulse WGSL.
pub fn convert_glsl_to_wgsl(glsl: &str) -> String {
    let mut s = glsl.to_string();
    let replacements = [
        ("vec2(", "vec2<f32>("),
        ("vec3(", "vec3<f32>("),
        ("vec4(", "vec4<f32>("),
        ("ivec2(", "vec2<i32>("),
        ("uvec2(", "vec2<u32>("),
        ("iTime", "u.time"),
        ("iResolution.xy", "u.resolution"),
        ("iResolution", "vec3<f32>(u.resolution, 1.0)"),
        ("texture(iChannel0,", "textureSample(tex0, samp,"),
        ("texture(iChannel1,", "textureSample(tex1, samp,"),
        ("float ", "var "),
        ("vec2 ", "var "),
        ("vec3 ", "var "),
        ("vec4 ", "var "),
    ];
    for (from, to) in replacements {
        s = s.replace(from, to);
    }
    if s.contains("mainImage") {
        s = s.replace(
            "void mainImage(out vec4<f32> fragColor, in vec2<f32> fragCoord)",
            "@fragment\nfn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32>",
        );
        s = s.replace(
            "void mainImage( out vec4<f32> fragColor, in vec2<f32> fragCoord )",
            "@fragment\nfn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32>",
        );
    } else if !s.contains("@fragment") {
        s = format!(
            "@fragment\nfn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {{\n{s}\n}}"
        );
    }
    s
}
