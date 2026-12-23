use crate::engine::texture_pool::{PooledTexture, TransientTexturePool};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuParticle {
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ParticleUniforms {
    pub time: f32,
    pub dt: f32,
    pub count: u32,
    pub turbulence: f32,
    pub damping: f32,
    pub attractor_strength: f32,
    pub energy: f32,
    pub point_size: f32,
    pub attractor_pos: [f32; 2],
    pub resolution: [f32; 2],
}

pub const SHADER_PARTICLE_COMPUTE: &str = r#"
struct Particle {
    pos: vec2<f32>,
    vel: vec2<f32>,
    color: vec4<f32>,
};

struct ParticleUniforms {
    time: f32,
    dt: f32,
    count: u32,
    turbulence: f32,
    damping: f32,
    attractor_strength: f32,
    energy: f32,
    point_size: f32,
    attractor_pos: vec2<f32>,
    resolution: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: ParticleUniforms;
@group(0) @binding(1) var<storage, read> particles_in: array<Particle>;
@group(0) @binding(2) var<storage, read_write> particles_out: array<Particle>;
@group(0) @binding(3) var flow_tex: texture_2d<f32>;
@group(0) @binding(4) var samp: sampler;

fn curl_field(p: vec2<f32>, t: f32) -> vec2<f32> {
    let a = sin(p.y * 5.3 + t * 0.8) + cos(p.x * 4.1 - t * 0.6);
    let b = cos(p.x * 5.7 - t * 0.7) - sin(p.y * 4.6 + t * 0.9);
    return vec2<f32>(a, b);
}

@compute @workgroup_size(256, 1, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= u.count) { return; }

    var p = particles_in[idx];
    let uv = p.pos * 0.5 + 0.5;
    let flow = textureSampleLevel(flow_tex, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).xy;

    let curl = curl_field(p.pos * 1.8, u.time) * u.turbulence * (1.0 + u.energy * 0.8);
    let to_attr = (u.attractor_pos * 2.0 - 1.0) - p.pos;
    let dist = max(length(to_attr), 0.04);
    let attr_force = (to_attr / dist) * u.attractor_strength / (0.3 + dist);

    let dt = min(u.dt, 0.033);
    p.vel = p.vel * u.damping + (curl + attr_force + flow * 4.0) * dt;
    p.pos = p.pos + p.vel * dt;

    // Wrap smoothly inside [-1, 1]
    if (p.pos.x < -1.05) { p.pos.x = 1.05; }
    if (p.pos.x > 1.05) { p.pos.x = -1.05; }
    if (p.pos.y < -1.05) { p.pos.y = 1.05; }
    if (p.pos.y > 1.05) { p.pos.y = -1.05; }

    let spd = clamp(length(p.vel) * 1.5, 0.0, 1.0);
    p.color = mix(
        vec4<f32>(0.12, 0.65, 1.0, 0.35),
        vec4<f32>(1.0, 0.25, 0.72, 0.65),
        spd
    );
    particles_out[idx] = p;
}
"#;

pub const SHADER_PARTICLE_RENDER: &str = r#"
struct Particle {
    pos: vec2<f32>,
    vel: vec2<f32>,
    color: vec4<f32>,
};

struct ParticleUniforms {
    time: f32,
    dt: f32,
    count: u32,
    turbulence: f32,
    damping: f32,
    attractor_strength: f32,
    energy: f32,
    point_size: f32,
    attractor_pos: vec2<f32>,
    resolution: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: ParticleUniforms;
@group(0) @binding(1) var<storage, read> particles: array<Particle>;

struct VOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32) -> VOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0)
    );
    let p = particles[iid];
    let c = corners[vid];
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let sz = u.point_size * (1.0 + u.energy * 0.4);
    var out: VOut;
    out.clip_pos = vec4<f32>(p.pos.x + c.x * sz / aspect, p.pos.y + c.y * sz, 0.0, 1.0);
    out.local_uv = c;
    out.color = p.color;
    return out;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let d = length(in.local_uv);
    let alpha = exp(-d * d * 3.2) * in.color.a;
    return vec4<f32>(in.color.rgb * alpha, alpha);
}
"#;

pub const SHADER_OPTICAL_FLOW: &str = r#"
struct TopUniforms {
    time: f32,
    delta_time: f32,
    resolution: vec2<f32>,
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: TopUniforms;
@group(0) @binding(1) var curr_tex: texture_2d<f32>;
@group(0) @binding(2) var prev_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var out_tex: texture_storage_2d<rgba16float, write>;

fn luma_at(tex: texture_2d<f32>, uv: vec2<f32>) -> f32 {
    let c = textureSampleLevel(tex, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@compute @workgroup_size(8, 8, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = vec2<u32>(u.resolution);
    if (gid.x >= dims.x || gid.y >= dims.y) { return; }

    let texel = vec2<f32>(1.0, 1.0) / max(u.resolution, vec2<f32>(1.0));
    let uv = (vec2<f32>(gid.xy) + 0.5) * texel;

    let gain = u.p0.x;
    let reg = max(u.p0.y, 0.002);
    let thresh = u.p0.z;

    var s_xx = 0.0;
    var s_yy = 0.0;
    var s_xy = 0.0;
    var s_xt = 0.0;
    var s_yt = 0.0;

    // 3x3 Lucas-Kanade window
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let p = uv + vec2<f32>(f32(dx), f32(dy)) * texel;
            let ix = (luma_at(curr_tex, p + vec2<f32>(texel.x, 0.0)) - luma_at(curr_tex, p - vec2<f32>(texel.x, 0.0))) * 0.5;
            let iy = (luma_at(curr_tex, p + vec2<f32>(0.0, texel.y)) - luma_at(curr_tex, p - vec2<f32>(0.0, texel.y))) * 0.5;
            let it = luma_at(curr_tex, p) - luma_at(prev_tex, p);

            s_xx = s_xx + ix * ix;
            s_yy = s_yy + iy * iy;
            s_xy = s_xy + ix * iy;
            s_xt = s_xt + ix * it;
            s_yt = s_yt + iy * it;
        }
    }

    let a11 = s_xx + reg;
    let a22 = s_yy + reg;
    let det = a11 * a22 - s_xy * s_xy;
    var flow = vec2<f32>(0.0, 0.0);
    if (abs(det) > 1e-6) {
        flow.x = -(a22 * s_xt - s_xy * s_yt) / det;
        flow.y = -(-s_xy * s_xt + a11 * s_yt) / det;
    }

    let mag = length(flow);
    if (mag < thresh) {
        flow = vec2<f32>(0.0, 0.0);
    }
    flow = clamp(flow * gain, vec2<f32>(-2.0), vec2<f32>(2.0));
    textureStore(out_tex, vec2<i32>(gid.xy), vec4<f32>(flow.x, flow.y, clamp(mag * gain, 0.0, 1.0), 1.0));
}
"#;

struct ParticleState {
    buffers: [wgpu::Buffer; 2],
    count: u32,
    flip: bool,
}

pub struct ParticleSimRenderer {
    compute_bgl: wgpu::BindGroupLayout,
    compute_pipeline: wgpu::ComputePipeline,
    render_bgl: wgpu::BindGroupLayout,
    render_pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    states: HashMap<u64, ParticleState>,
}

impl ParticleSimRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let compute_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ParticleCompute BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let compute_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ParticleCompute PL"),
            bind_group_layouts: &[Some(&compute_bgl)],
            immediate_size: 0,
        });

        let c_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ParticleCompute Shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_PARTICLE_COMPUTE.into()),
        });
        let compute_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("ParticleCompute Pipeline"),
            layout: Some(&compute_pl),
            module: &c_mod,
            entry_point: Some("cs_main"),
            compilation_options: Default::default(),
            cache: None,
        });

        let render_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ParticleRender BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let render_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ParticleRender PL"),
            bind_group_layouts: &[Some(&render_bgl)],
            immediate_size: 0,
        });
        let r_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ParticleRender Shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_PARTICLE_RENDER.into()),
        });
        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ParticleRender Pipeline"),
            layout: Some(&render_pl),
            vertex: wgpu::VertexState {
                module: &r_mod,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &r_mod,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ParticleUniforms"),
            size: std::mem::size_of::<ParticleUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            compute_bgl,
            compute_pipeline,
            render_bgl,
            render_pipeline,
            uniform_buf,
            states: HashMap::new(),
        }
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pool: &mut TransientTexturePool,
        node_id: u64,
        resolution: [u32; 2],
        time: f32,
        dt: f32,
        count: u32,
        turbulence: f32,
        damping: f32,
        attractor_strength: f32,
        attractor_pos: [f32; 2],
        energy: f32,
        point_size: f32,
        flow_tex: Option<&PooledTexture>,
    ) -> PooledTexture {
        let count = count.clamp(1_000, 1_000_000);
        let needs_alloc = self
            .states
            .get(&node_id)
            .map(|s| s.count != count)
            .unwrap_or(true);

        if needs_alloc {
            let mut init = Vec::with_capacity(count as usize);
            for i in 0..count {
                let f = i as f32;
                let rx = ((f * 12.9898).sin() * 43758.5453).fract() * 2.0 - 1.0;
                let ry = ((f * 78.233).sin() * 24634.6345).fract() * 2.0 - 1.0;
                init.push(GpuParticle {
                    pos: [rx, ry],
                    vel: [0.0, 0.0],
                    color: [0.2, 0.7, 1.0, 0.4],
                });
            }
            let bytes = bytemuck::cast_slice(&init);
            let buf_a = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Particles A"),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            });
            let buf_b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Particles B"),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            });
            self.states.insert(
                node_id,
                ParticleState {
                    buffers: [buf_a, buf_b],
                    count,
                    flip: false,
                },
            );
        }

        let w = resolution[0].max(16);
        let h = resolution[1].max(16);
        let out_tex = pool.acquire(device, w, h);

        let uniforms = ParticleUniforms {
            time,
            dt,
            count,
            turbulence,
            damping,
            attractor_strength,
            energy,
            point_size,
            attractor_pos,
            resolution: [w as f32, h as f32],
        };
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let st = self.states.get_mut(&node_id).unwrap();
        let (in_buf, out_buf) = if st.flip {
            (&st.buffers[1], &st.buffers[0])
        } else {
            (&st.buffers[0], &st.buffers[1])
        };
        st.flip = !st.flip;

        let flow = flow_tex.unwrap_or(&pool.fallback_black);
        let c_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ParticleCompute BG"),
            layout: &self.compute_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: in_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: out_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&flow.view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&pool.sampler),
                },
            ],
        });

        {
            let mut cp = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("ParticleCompute Pass"),
                timestamp_writes: None,
            });
            cp.set_pipeline(&self.compute_pipeline);
            cp.set_bind_group(0, &c_bg, &[]);
            cp.dispatch_workgroups(count.div_ceil(256), 1, 1);
        }

        let r_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ParticleRender BG"),
            layout: &self.render_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ParticleRender Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &out_tex.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.008,
                            g: 0.01,
                            b: 0.02,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(&self.render_pipeline);
            rp.set_bind_group(0, &r_bg, &[]);
            rp.draw(0..6, 0..count);
        }

        out_tex
    }
}

pub struct OpticalFlowCache {
    pub prev_frames: HashMap<u64, PooledTexture>,
}

impl OpticalFlowCache {
    pub fn new() -> Self {
        Self {
            prev_frames: HashMap::new(),
        }
    }
}
