pub mod shaders;

use crate::engine::texture_pool::{PooledTexture, TransientTexturePool};
use crate::nodes::mat::MatData;
use crate::nodes::{NodeKind, SdfCombineOp};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex3D {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Debug, Clone, Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex3D>,
    pub indices: Vec<u32>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuSdfPrim {
    pub pos_shape: [f32; 4],
    pub size_op: [f32; 4],
    pub color_k: [f32; 4],
}

impl Default for GpuSdfPrim {
    fn default() -> Self {
        Self {
            pos_shape: [0.0; 4],
            size_op: [0.5, 0.5, 0.5, 0.0],
            color_k: [0.3, 0.8, 1.0, 0.25],
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RaymarchUniforms {
    pub time: f32,
    pub prim_count: u32,
    pub max_steps: u32,
    pub ambient: f32,
    pub resolution: [f32; 2],
    pub fov_rad: f32,
    pub glow: f32,
    pub cam_pos: [f32; 4],
    pub cam_target: [f32; 4],
    pub light_dir: [f32; 4],
    pub light_col: [f32; 4],
    pub prims: [GpuSdfPrim; 16],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Render3DUniforms {
    pub mvp: [[f32; 4]; 4],
    pub model: [[f32; 4]; 4],
    pub cam_pos: [f32; 4],
    pub light_dir: [f32; 4],
    pub light_col: [f32; 4],
    pub base_color: [f32; 4],
    pub pbr_params: [f32; 4],
    pub emissive: [f32; 4],
    pub instance_offsets: [[f32; 4]; 64],
}

#[derive(Debug, Clone)]
pub struct SopData {
    pub prims: Vec<GpuSdfPrim>,
    pub mesh: MeshData,
    pub instances: Vec<[f32; 4]>,
    pub cam_pos: [f32; 3],
    pub cam_target: [f32; 3],
    pub fov_deg: f32,
    pub light_dir: [f32; 3],
    pub light_col: [f32; 3],
    pub light_intensity: f32,
}

impl Default for SopData {
    fn default() -> Self {
        Self {
            prims: vec![GpuSdfPrim::default()],
            mesh: gen_sphere(0.8, 16, 24),
            instances: vec![[0.0; 4]],
            cam_pos: [0.0, 1.4, 3.8],
            cam_target: [0.0, 0.0, 0.0],
            fov_deg: 50.0,
            light_dir: [0.6, 0.8, 0.5],
            light_col: [1.0, 0.96, 0.9],
            light_intensity: 1.2,
        }
    }
}

pub struct RaymarchRenderer {
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
}

impl RaymarchRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Raymarch BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Raymarch PipelineLayout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Raymarch Shader"),
            source: wgpu::ShaderSource::Wgsl(shaders::SHADER_RAYMARCH.into()),
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Raymarch Pipeline"),
            layout: Some(&pipeline_layout),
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
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Raymarch Uniforms"),
            size: std::mem::size_of::<RaymarchUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Raymarch BG"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        Self {
            bind_group,
            uniform_buf,
            pipeline,
        }
    }

    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pool: &mut TransientTexturePool,
        resolution: [u32; 2],
        time: f32,
        scene: &SopData,
        cam: Option<&SopData>,
        light: Option<&SopData>,
        max_steps: u32,
        ambient: f32,
        glow: f32,
    ) -> PooledTexture {
        let w = resolution[0].max(16);
        let h = resolution[1].max(16);
        let out_tex = pool.acquire(device, w, h);

        let cam_src = cam.unwrap_or(scene);
        let light_src = light.unwrap_or(scene);

        let mut prims_arr = [GpuSdfPrim::default(); 16];
        let count = scene.prims.len().min(16);
        prims_arr[..count].copy_from_slice(&scene.prims[..count]);

        let uniforms = RaymarchUniforms {
            time,
            prim_count: count as u32,
            max_steps,
            ambient,
            resolution: [w as f32, h as f32],
            fov_rad: cam_src.fov_deg.to_radians(),
            glow,
            cam_pos: [cam_src.cam_pos[0], cam_src.cam_pos[1], cam_src.cam_pos[2], 1.0],
            cam_target: [
                cam_src.cam_target[0],
                cam_src.cam_target[1],
                cam_src.cam_target[2],
                1.0,
            ],
            light_dir: [
                light_src.light_dir[0],
                light_src.light_dir[1],
                light_src.light_dir[2],
                0.0,
            ],
            light_col: [
                light_src.light_col[0],
                light_src.light_col[1],
                light_src.light_col[2],
                light_src.light_intensity,
            ],
            prims: prims_arr,
        };

        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Raymarch Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &out_tex.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(&self.pipeline);
        rp.set_bind_group(0, &self.bind_group, &[]);
        rp.draw(0..3, 0..1);

        out_tex
    }
}

pub struct MeshRenderer {
    bgl: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    pipeline_solid: wgpu::RenderPipeline,
    depth_tex: Option<(u32, u32, wgpu::TextureView)>,
}

impl MeshRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PBR3D BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("PBR3D Uniforms"),
            size: std::mem::size_of::<Render3DUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PBR3D PL"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PBR3D Shader"),
            source: wgpu::ShaderSource::Wgsl(shaders::SHADER_PBR_3D.into()),
        });

        let vbuf_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex3D>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        };

        let pipeline_solid = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PBR3D Pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[Some(vbuf_layout)],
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
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            bgl,
            uniform_buf,
            pipeline_solid,
            depth_tex: None,
        }
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pool: &mut TransientTexturePool,
        resolution: [u32; 2],
        mesh: &MeshData,
        instances: &[[f32; 4]],
        model_trs: ([f32; 3], [f32; 3], [f32; 3]),
        mat: &MatData,
        color_map: Option<&PooledTexture>,
        cam: Option<&SopData>,
        light: Option<&SopData>,
        ambient: f32,
        exposure: f32,
    ) -> PooledTexture {
        let w = resolution[0].max(16);
        let h = resolution[1].max(16);
        let out_tex = pool.acquire(device, w, h);

        if mesh.vertices.is_empty() || mesh.indices.is_empty() {
            return out_tex;
        }

        let need_depth = self
            .depth_tex
            .as_ref()
            .map(|(dw, dh, _)| *dw != w || *dh != h)
            .unwrap_or(true);
        if need_depth {
            let dt = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Render3D Depth"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth_tex = Some((w, h, dt.create_view(&wgpu::TextureViewDescriptor::default())));
        }

        let default_sop = SopData::default();
        let cam_src = cam.unwrap_or(&default_sop);
        let light_src = light.unwrap_or(&default_sop);

        let model = mat4_trs(model_trs.0, model_trs.1, model_trs.2);
        let view = mat4_look_at(cam_src.cam_pos, cam_src.cam_target, [0.0, 1.0, 0.0]);
        let proj = mat4_perspective(cam_src.fov_deg.to_radians(), w as f32 / h as f32, 0.05, 100.0);
        let mvp = mat4_mul(proj, mat4_mul(view, model));

        let mut inst_arr = [[0.0f32; 4]; 64];
        let inst_count = instances.len().clamp(1, 64);
        if !instances.is_empty() {
            inst_arr[..inst_count].copy_from_slice(&instances[..inst_count]);
        }

        let uniforms = Render3DUniforms {
            mvp,
            model,
            cam_pos: [cam_src.cam_pos[0], cam_src.cam_pos[1], cam_src.cam_pos[2], 1.0],
            light_dir: [
                light_src.light_dir[0],
                light_src.light_dir[1],
                light_src.light_dir[2],
                0.0,
            ],
            light_col: [
                light_src.light_col[0],
                light_src.light_col[1],
                light_src.light_col[2],
                light_src.light_intensity,
            ],
            base_color: mat.base_color,
            pbr_params: [mat.metallic, mat.roughness, ambient, exposure],
            emissive: [
                mat.emissive[0],
                mat.emissive[1],
                mat.emissive[2],
                if color_map.is_some() { 1.0 } else { 0.0 },
            ],
            instance_offsets: inst_arr,
        };

        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        let tex_view = color_map
            .map(|t| &*t.view)
            .unwrap_or(&*pool.fallback_black.view);
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PBR3D BG"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&pool.sampler),
                },
            ],
        });

        let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("SOP VBuf"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("SOP IBuf"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let (_, _, depth_view) = self.depth_tex.as_ref().unwrap();
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render3D Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &out_tex.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.02,
                        g: 0.025,
                        b: 0.04,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(&self.pipeline_solid);
        rp.set_bind_group(0, &bg, &[]);
        rp.set_vertex_buffer(0, vbuf.slice(..));
        rp.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
        rp.draw_indexed(0..mesh.indices.len() as u32, 0, 0..inst_count as u32);

        out_tex
    }
}

// --- Procedural 3D Mesh Generators ---

pub fn gen_grid(size: [f32; 2], rows: u32, cols: u32) -> MeshData {
    let r = rows.clamp(2, 64);
    let c = cols.clamp(2, 64);
    let mut vertices = Vec::with_capacity(((r + 1) * (c + 1)) as usize);
    let mut indices = Vec::new();
    for iy in 0..=r {
        let v = iy as f32 / r as f32;
        for ix in 0..=c {
            let u = ix as f32 / c as f32;
            vertices.push(Vertex3D {
                pos: [(u - 0.5) * size[0], 0.0, (v - 0.5) * size[1]],
                normal: [0.0, 1.0, 0.0],
                uv: [u, v],
            });
        }
    }
    for iy in 0..r {
        for ix in 0..c {
            let i0 = iy * (c + 1) + ix;
            let i1 = i0 + 1;
            let i2 = i0 + (c + 1);
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }
    MeshData { vertices, indices }
}

pub fn gen_sphere(radius: f32, rings: u32, segments: u32) -> MeshData {
    let r = rings.clamp(4, 48);
    let s = segments.clamp(6, 64);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for iy in 0..=r {
        let v = iy as f32 / r as f32;
        let phi = v * std::f32::consts::PI;
        for ix in 0..=s {
            let u = ix as f32 / s as f32;
            let theta = u * std::f32::consts::TAU;
            let nx = phi.sin() * theta.cos();
            let ny = phi.cos();
            let nz = phi.sin() * theta.sin();
            vertices.push(Vertex3D {
                pos: [nx * radius, ny * radius, nz * radius],
                normal: [nx, ny, nz],
                uv: [u, v],
            });
        }
    }
    for iy in 0..r {
        for ix in 0..s {
            let i0 = iy * (s + 1) + ix;
            let i1 = i0 + 1;
            let i2 = i0 + (s + 1);
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
        }
    }
    MeshData { vertices, indices }
}

pub fn gen_box(size: [f32; 3]) -> MeshData {
    let hx = size[0] * 0.5;
    let hy = size[1] * 0.5;
    let hz = size[2] * 0.5;
    let faces = [
        ([0.0, 0.0, 1.0], [[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]]),
        ([0.0, 0.0, -1.0], [[hx, -hy, -hz], [-hx, -hy, -hz], [-hx, hy, -hz], [hx, hy, -hz]]),
        ([1.0, 0.0, 0.0], [[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]]),
        ([-1.0, 0.0, 0.0], [[-hx, -hy, -hz], [-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz]]),
        ([0.0, 1.0, 0.0], [[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]]),
        ([0.0, -1.0, 0.0], [[-hx, -hy, -hz], [hx, -hy, -hz], [hx, -hy, hz], [-hx, -hy, hz]]),
    ];
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (fi, (n, pts)) in faces.iter().enumerate() {
        let base = (fi * 4) as u32;
        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        for (i, p) in pts.iter().enumerate() {
            vertices.push(Vertex3D {
                pos: *p,
                normal: *n,
                uv: uvs[i],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    MeshData { vertices, indices }
}

pub fn gen_torus(major_r: f32, minor_r: f32, rings: u32, segments: u32) -> MeshData {
    let r = rings.clamp(6, 48);
    let s = segments.clamp(6, 48);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for iy in 0..=r {
        let v = iy as f32 / r as f32;
        let phi = v * std::f32::consts::TAU;
        for ix in 0..=s {
            let u = ix as f32 / s as f32;
            let theta = u * std::f32::consts::TAU;
            let cx = theta.cos();
            let sx = theta.sin();
            let cp = phi.cos();
            let sp = phi.sin();
            let px = (major_r + minor_r * cp) * cx;
            let py = minor_r * sp;
            let pz = (major_r + minor_r * cp) * sx;
            vertices.push(Vertex3D {
                pos: [px, py, pz],
                normal: [cp * cx, sp, cp * sx],
                uv: [u, v],
            });
        }
    }
    for iy in 0..r {
        for ix in 0..s {
            let i0 = iy * (s + 1) + ix;
            let i1 = i0 + 1;
            let i2 = i0 + (s + 1);
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }
    MeshData { vertices, indices }
}

pub fn evaluate_sop_node(
    kind: &NodeKind,
    time: f32,
    in0: Option<&SopData>,
    in1: Option<&SopData>,
    resolved_params: &HashMap<String, f32>,
) -> SopData {
    let get_p = |key: &str, default: f32| -> f32 {
        resolved_params.get(key).copied().unwrap_or(default)
    };

    match kind {
        NodeKind::GridSop { size, rows, cols } => SopData {
            mesh: gen_grid([get_p("sx", size[0]), get_p("sy", size[1])], *rows, *cols),
            ..Default::default()
        },
        NodeKind::SphereSop {
            radius,
            rings,
            segments,
        } => SopData {
            mesh: gen_sphere(get_p("radius", *radius), *rings, *segments),
            ..Default::default()
        },
        NodeKind::BoxSop { size } => SopData {
            mesh: gen_box([
                get_p("sx", size[0]),
                get_p("sy", size[1]),
                get_p("sz", size[2]),
            ]),
            ..Default::default()
        },
        NodeKind::TorusSop {
            major_radius,
            minor_radius,
            rings,
            segments,
        } => SopData {
            mesh: gen_torus(
                get_p("major", *major_radius),
                get_p("minor", *minor_radius),
                *rings,
                *segments,
            ),
            ..Default::default()
        },
        NodeKind::TransformSop {
            translate,
            rotate_deg,
            scale,
        } => {
            let mut out = in0.cloned().unwrap_or_default();
            let t = [
                get_p("tx", translate[0]),
                get_p("ty", translate[1]),
                get_p("tz", translate[2]),
            ];
            let r = [
                get_p("rx", rotate_deg[0]),
                get_p("ry", rotate_deg[1]),
                get_p("rz", rotate_deg[2]),
            ];
            let s = [
                get_p("sx", scale[0]),
                get_p("sy", scale[1]),
                get_p("sz", scale[2]),
            ];
            let m = mat4_trs(t, r, s);
            for v in &mut out.mesh.vertices {
                v.pos = mat4_mul_point(m, v.pos);
                v.normal = normalize3(mat4_mul_vec(m, v.normal));
            }
            out
        }
        NodeKind::NoiseSop {
            amplitude,
            frequency,
            speed,
        } => {
            let mut out = in0.cloned().unwrap_or_default();
            let amp = get_p("amplitude", *amplitude);
            let freq = get_p("frequency", *frequency);
            let spd = get_p("speed", *speed);
            for v in &mut out.mesh.vertices {
                let d = (v.pos[0] * freq + time * spd).sin()
                    * (v.pos[1] * freq - time * spd * 0.7).cos()
                    * (v.pos[2] * freq + time * spd * 0.5).sin();
                v.pos[0] += v.normal[0] * d * amp;
                v.pos[1] += v.normal[1] * d * amp;
                v.pos[2] += v.normal[2] * d * amp;
            }
            out
        }
        NodeKind::MergeSop => {
            let mut out = in0.cloned().unwrap_or_default();
            if let Some(b) = in1 {
                let offset = out.mesh.vertices.len() as u32;
                out.mesh.vertices.extend_from_slice(&b.mesh.vertices);
                out.mesh
                    .indices
                    .extend(b.mesh.indices.iter().map(|i| i + offset));
            }
            out
        }
        NodeKind::CopySop {
            count,
            radius,
            height_step,
            twist_deg,
        } => {
            let mut out = in0.cloned().unwrap_or_default();
            let n = (*count).clamp(1, 64);
            let r = get_p("radius", *radius);
            let hs = get_p("height_step", *height_step);
            let tw = get_p("twist_deg", *twist_deg).to_radians();
            out.instances = (0..n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let ang = t * std::f32::consts::TAU + time * 0.4;
                    let y = (i as f32 - (n as f32 - 1.0) * 0.5) * hs;
                    [ang.cos() * r, y, ang.sin() * r, ang + i as f32 * tw]
                })
                .collect();
            out
        }
        NodeKind::SdfPrimitive {
            shape,
            position,
            size,
            color,
        } => {
            let px = get_p("px", position[0]);
            let py = get_p("py", position[1]);
            let pz = get_p("pz", position[2]);
            let sx = get_p("sx", size[0]);
            let sy = get_p("sy", size[1]);
            let sz = get_p("sz", size[2]);
            SopData {
                prims: vec![GpuSdfPrim {
                    pos_shape: [px, py, pz, shape.as_u32() as f32],
                    size_op: [sx, sy, sz, 0.0],
                    color_k: [color[0], color[1], color[2], 0.25],
                }],
                ..Default::default()
            }
        }
        NodeKind::SdfCombine { op, smooth_k } => {
            let mut res = in0.cloned().unwrap_or_default();
            let k = get_p("smooth_k", *smooth_k);
            let op_code = match op {
                SdfCombineOp::Union => 0.0,
                SdfCombineOp::SmoothUnion => 1.0,
                SdfCombineOp::Subtract => 2.0,
                SdfCombineOp::Intersect => 3.0,
            };
            if let Some(b) = in1 {
                for mut p in b.prims.clone() {
                    p.size_op[3] = op_code;
                    p.color_k[3] = k;
                    res.prims.push(p);
                }
            }
            res
        }
        NodeKind::MeshGen {
            subdivisions: _,
            radius,
            twist,
            instance_count,
        } => {
            let count = (*instance_count).clamp(1, 16);
            let r = get_p("radius", *radius);
            let tw = get_p("twist", *twist);
            let mut prims = Vec::with_capacity(count as usize);
            for i in 0..count {
                let a = (i as f32 / count as f32) * std::f32::consts::TAU + time * 0.5;
                let y = (a * tw).sin() * 0.35;
                let x = a.cos() * r;
                let z = a.sin() * r;
                prims.push(GpuSdfPrim {
                    pos_shape: [x, y, z, 0.0],
                    size_op: [0.22, 0.22, 0.22, 1.0],
                    color_k: [
                        0.4 + 0.5 * a.cos(),
                        0.6 + 0.4 * (a + 2.0).sin(),
                        0.95,
                        0.35,
                    ],
                });
            }
            SopData {
                prims,
                ..Default::default()
            }
        }
        NodeKind::Camera {
            position,
            target,
            fov_deg,
        } => SopData {
            cam_pos: [
                get_p("px", position[0]),
                get_p("py", position[1]),
                get_p("pz", position[2]),
            ],
            cam_target: *target,
            fov_deg: get_p("fov", *fov_deg),
            ..Default::default()
        },
        NodeKind::Light {
            direction,
            color,
            intensity,
        } => SopData {
            light_dir: *direction,
            light_col: *color,
            light_intensity: get_p("intensity", *intensity),
            ..Default::default()
        },
        _ => SopData::default(),
    }
}

// --- Lightweight Column-Major Mat4 Helpers ---

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn mat4_mul(a: [[f32; 4]; 4], b: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
        }
    }
    out
}

fn mat4_mul_point(m: [[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0],
        m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1],
        m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2],
    ]
}

fn mat4_mul_vec(m: [[f32; 4]; 4], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
    ]
}

fn mat4_trs(t: [f32; 3], r_deg: [f32; 3], s: [f32; 3]) -> [[f32; 4]; 4] {
    let (sx, cx) = r_deg[0].to_radians().sin_cos();
    let (sy, cy) = r_deg[1].to_radians().sin_cos();
    let (sz, cz) = r_deg[2].to_radians().sin_cos();
    let rx = [[1.0, 0.0, 0.0, 0.0], [0.0, cx, sx, 0.0], [0.0, -sx, cx, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let ry = [[cy, 0.0, -sy, 0.0], [0.0, 1.0, 0.0, 0.0], [sy, 0.0, cy, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let rz = [[cz, sz, 0.0, 0.0], [-sz, cz, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let sc = [[s[0], 0.0, 0.0, 0.0], [0.0, s[1], 0.0, 0.0], [0.0, 0.0, s[2], 0.0], [0.0, 0.0, 0.0, 1.0]];
    let mut m = mat4_mul(rz, mat4_mul(ry, mat4_mul(rx, sc)));
    m[3][0] = t[0];
    m[3][1] = t[1];
    m[3][2] = t[2];
    m
}

fn mat4_look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [[f32; 4]; 4] {
    let f = normalize3(sub3(target, eye));
    let s = normalize3(cross3(f, up));
    let u = cross3(s, f);
    [
        [s[0], u[0], -f[0], 0.0],
        [s[1], u[1], -f[1], 0.0],
        [s[2], u[2], -f[2], 0.0],
        [-dot3(s, eye), -dot3(u, eye), dot3(f, eye), 1.0],
    ]
}

fn mat4_perspective(fov_rad: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
    let f = 1.0 / (fov_rad * 0.5).tan().max(1e-4);
    let nf = 1.0 / (near - far);
    [
        [f / aspect.max(0.01), 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far * nf, -1.0],
        [0.0, 0.0, (far * near) * nf, 0.0],
    ]
}
