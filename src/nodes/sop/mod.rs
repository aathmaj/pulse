pub mod shaders;

use crate::engine::texture_pool::{PooledTexture, TransientTexturePool};
use crate::nodes::{NodeKind, SdfCombineOp};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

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

#[derive(Debug, Clone)]
pub struct SopData {
    pub prims: Vec<GpuSdfPrim>,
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
            cam_pos: [0.0, 1.2, 3.8],
            cam_target: [0.0, 0.0, 0.0],
            fov_deg: 50.0,
            light_dir: [0.6, 0.8, 0.5],
            light_col: [1.0, 0.96, 0.9],
            light_intensity: 1.2,
        }
    }
}

pub struct RaymarchRenderer {
    bind_group_layout: wgpu::BindGroupLayout,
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

        Self {
            bind_group_layout,
            pipeline,
        }
    }

    pub fn render(
        &self,
        device: &wgpu::Device,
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

        let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Raymarch Uniforms"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Raymarch BG"),
            layout: &self.bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            }],
        });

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
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);

        out_tex
    }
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
