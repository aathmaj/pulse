use std::collections::HashMap;
use std::hash::{Hash, Hasher};

pub const TOP_PREAMBLE: &str = r#"
struct TopUniforms {
    time: f32,
    delta_time: f32,
    resolution: vec2<f32>,
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: TopUniforms;
@group(0) @binding(1) var tex0: texture_2d<f32>;
@group(0) @binding(2) var tex1: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var out: VertexOut;
    let x = f32((idx << 1u) & 2u);
    let y = f32(idx & 2u);
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}
"#;

pub fn hash_str(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Validates WGSL source with `naga` so invalid user edits never panic `wgpu`.
pub fn validate_wgsl(full_source: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(full_source)
        .map_err(|err| err.emit_to_string(full_source))?;
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .map_err(|err| format!("Validation error: {err:?}"))?;
    Ok(())
}

struct CachedPipeline {
    source_hash: u64,
    pipeline: wgpu::RenderPipeline,
}

pub struct ShaderCache {
    pipelines: HashMap<String, CachedPipeline>,
    pub shader_errors: HashMap<u64, String>,
}

impl ShaderCache {
    pub fn new() -> Self {
        Self {
            pipelines: HashMap::new(),
            shader_errors: HashMap::new(),
        }
    }

    /// Compiles (or retrieves cached) a fullscreen TOP render pipeline.
    /// `node_id` is used to record per-node naga compiler errors without panicking.
    pub fn get_or_compile(
        &mut self,
        device: &wgpu::Device,
        pipeline_layout: &wgpu::PipelineLayout,
        format: wgpu::TextureFormat,
        key: &str,
        fragment_body: &str,
        node_id: Option<u64>,
    ) -> Option<&wgpu::RenderPipeline> {
        let full_source = format!("{TOP_PREAMBLE}\n{fragment_body}");
        let src_hash = hash_str(&full_source);

        let needs_compile = match self.pipelines.get(key) {
            Some(c) => c.source_hash != src_hash,
            None => true,
        };

        if needs_compile {
            if let Err(err_msg) = validate_wgsl(&full_source) {
                if let Some(id) = node_id {
                    self.shader_errors.insert(id, err_msg);
                }
                // Return previous valid pipeline if one exists!
                return self.pipelines.get(key).map(|c| &c.pipeline);
            }

            if let Some(id) = node_id {
                self.shader_errors.remove(&id);
            }

            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(key),
                source: wgpu::ShaderSource::Wgsl(full_source.into()),
            });

            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(key),
                layout: Some(pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

            self.pipelines.insert(
                key.to_string(),
                CachedPipeline {
                    source_hash: src_hash,
                    pipeline,
                },
            );
        }

        self.pipelines.get(key).map(|c| &c.pipeline)
    }
}
