pub mod shaders;
pub mod webcam;

use crate::engine::shader::ShaderCache;
use crate::engine::texture_pool::{PooledTexture, TopUniforms, TransientTexturePool};
use crate::nodes::NodeKind;
use shaders::*;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

pub struct WebcamUploadCache {
    pub captures: HashMap<u64, webcam::WebcamCapture>,
    pub staging_textures: HashMap<u64, PooledTexture>,
}

impl WebcamUploadCache {
    pub fn new() -> Self {
        Self {
            captures: HashMap::new(),
            staging_textures: HashMap::new(),
        }
    }
}

pub fn render_top_node(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    pool: &mut TransientTexturePool,
    shaders: &mut ShaderCache,
    webcams: &mut WebcamUploadCache,
    node_id: u64,
    kind: &NodeKind,
    bypass: bool,
    resolution: [u32; 2],
    time: f32,
    dt: f32,
    in0: Option<&PooledTexture>,
    in1: Option<&PooledTexture>,
    resolved_params: &HashMap<String, f32>,
) -> PooledTexture {
    let w = resolution[0].max(16);
    let h = resolution[1].max(16);

    if bypass {
        return in0.cloned().unwrap_or_else(|| pool.acquire(device, w, h));
    }

    let get_p = |key: &str, default: f32| -> f32 {
        resolved_params.get(key).copied().unwrap_or(default)
    };

    let mut uniforms = TopUniforms {
        time,
        delta_time: dt,
        resolution: [w as f32, h as f32],
        ..Default::default()
    };

    // Handle Feedback double buffering specially
    if let NodeKind::Feedback { decay, reset } = kind {
        let (prev_tex, curr_tex) = pool.feedback_pair(device, node_id, w, h);
        uniforms.p0 = [get_p("decay", *decay), if *reset { 1.0 } else { 0.0 }, 0.0, 0.0];

        let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Feedback Uniforms"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let bg = pool.create_bind_group(device, &ubuf, in0, Some(&prev_tex));
        if let Some(pipeline) = shaders.get_or_compile(
            device,
            &pool.pipeline_layout,
            pool.format,
            "builtin:feedback",
            SHADER_FEEDBACK,
            None,
        ) {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Feedback Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &curr_tex.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(pipeline);
            rp.set_bind_group(0, &bg, &[]);
            rp.draw(0..3, 0..1);
        }
        pool.swap_feedback(node_id);
        return curr_tex;
    }

    // Handle Webcam upload -> Rgba8Unorm staging -> Rgba16Float pooled blit
    if let NodeKind::Webcam {
        device_index,
        active,
    } = kind
    {
        let out_tex = pool.acquire(device, w, h);
        if *active {
            let needs_restart = webcams
                .captures
                .get(&node_id)
                .map(|c| c.device_index != *device_index)
                .unwrap_or(true);
            if needs_restart {
                webcams
                    .captures
                    .insert(node_id, webcam::WebcamCapture::start(*device_index));
            }
            if let Some(cap) = webcams.captures.get_mut(&node_id) {
                if let Some(frame) = cap.poll_latest() {
                    let fw = frame.width.max(1);
                    let fh = frame.height.max(1);
                    let needs_tex = webcams
                        .staging_textures
                        .get(&node_id)
                        .map(|t| t.width != fw || t.height != fh)
                        .unwrap_or(true);
                    if needs_tex {
                        let tex = std::sync::Arc::new(device.create_texture(
                            &wgpu::TextureDescriptor {
                                label: Some("Webcam Staging Rgba8"),
                                size: wgpu::Extent3d {
                                    width: fw,
                                    height: fh,
                                    depth_or_array_layers: 1,
                                },
                                mip_level_count: 1,
                                sample_count: 1,
                                dimension: wgpu::TextureDimension::D2,
                                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                                usage: wgpu::TextureUsages::TEXTURE_BINDING
                                    | wgpu::TextureUsages::COPY_DST,
                                view_formats: &[],
                            },
                        ));
                        let view = std::sync::Arc::new(
                            tex.create_view(&wgpu::TextureViewDescriptor::default()),
                        );
                        webcams.staging_textures.insert(
                            node_id,
                            PooledTexture {
                                texture: tex,
                                view,
                                width: fw,
                                height: fh,
                            },
                        );
                    }
                    if let Some(st) = webcams.staging_textures.get(&node_id) {
                        queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &st.texture,
                                mip_level: 0,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            &frame.rgba,
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(4 * fw),
                                rows_per_image: Some(fh),
                            },
                            wgpu::Extent3d {
                                width: fw,
                                height: fh,
                                depth_or_array_layers: 1,
                            },
                        );
                    }
                }
            }
        } else {
            webcams.captures.remove(&node_id);
        }

        let src = webcams.staging_textures.get(&node_id);
        let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Webcam Uniforms"),
            contents: bytemuck::bytes_of(&uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = pool.create_bind_group(device, &ubuf, src, None);
        if let Some(pipeline) = shaders.get_or_compile(
            device,
            &pool.pipeline_layout,
            pool.format,
            "builtin:passthrough",
            SHADER_PASSTHROUGH,
            None,
        ) {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Webcam Blit"),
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
            rp.set_pipeline(pipeline);
            rp.set_bind_group(0, &bg, &[]);
            rp.draw(0..3, 0..1);
        }
        return out_tex;
    }

    let (shader_key, shader_src, custom_node_id): (String, &str, Option<u64>) = match kind {
        NodeKind::Noise {
            scale,
            speed,
            octaves,
            seed,
            monochrome,
        } => {
            uniforms.p0 = [
                get_p("scale", *scale),
                get_p("speed", *speed),
                *octaves as f32,
                get_p("seed", *seed),
            ];
            uniforms.p1 = [if *monochrome { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0];
            ("builtin:noise".to_string(), SHADER_NOISE, None)
        }
        NodeKind::Ramp {
            angle,
            phase,
            color_a,
            color_b,
        } => {
            uniforms.p0 = [get_p("angle", *angle), get_p("phase", *phase), 0.0, 0.0];
            uniforms.p1 = *color_a;
            uniforms.p2 = *color_b;
            ("builtin:ramp".to_string(), SHADER_RAMP, None)
        }
        NodeKind::Transform {
            translate,
            rotate_deg,
            scale,
        } => {
            uniforms.p0 = [
                get_p("tx", translate[0]),
                get_p("ty", translate[1]),
                get_p("rotate", *rotate_deg),
                get_p("sx", scale[0]),
            ];
            uniforms.p1 = [get_p("sy", scale[1]), 0.0, 0.0, 0.0];
            ("builtin:transform".to_string(), SHADER_TRANSFORM, None)
        }
        NodeKind::Composite { mode, opacity } => {
            uniforms.p0 = [mode.as_u32() as f32, get_p("opacity", *opacity), 0.0, 0.0];
            ("builtin:composite".to_string(), SHADER_COMPOSITE, None)
        }
        NodeKind::Displace { strength, midpoint } => {
            uniforms.p0 = [
                get_p("sx", strength[0]),
                get_p("sy", strength[1]),
                get_p("midpoint", *midpoint),
                0.0,
            ];
            ("builtin:displace".to_string(), SHADER_DISPLACE, None)
        }
        NodeKind::Level {
            brightness,
            contrast,
            gamma,
            saturation,
        } => {
            uniforms.p0 = [
                get_p("brightness", *brightness),
                get_p("contrast", *contrast),
                get_p("gamma", *gamma),
                get_p("saturation", *saturation),
            ];
            ("builtin:level".to_string(), SHADER_LEVEL, None)
        }
        NodeKind::Blur { radius, passes: _ } => {
            uniforms.p0 = [get_p("radius", *radius), 0.0, 0.0, 0.0];
            ("builtin:blur".to_string(), SHADER_BLUR, None)
        }
        NodeKind::Edge {
            strength,
            threshold,
        } => {
            uniforms.p0 = [
                get_p("strength", *strength),
                get_p("threshold", *threshold),
                0.0,
                0.0,
            ];
            ("builtin:edge".to_string(), SHADER_EDGE, None)
        }
        NodeKind::CustomShader { wgsl_code } => (
            format!("custom:{node_id}"),
            wgsl_code.as_str(),
            Some(node_id),
        ),
        NodeKind::Out { .. } => ("builtin:passthrough".to_string(), SHADER_PASSTHROUGH, None),
        _ => ("builtin:passthrough".to_string(), SHADER_PASSTHROUGH, None),
    };

    let out_tex = pool.acquire(device, w, h);
    let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("TOP Uniforms"),
        contents: bytemuck::bytes_of(&uniforms),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let bg = pool.create_bind_group(device, &ubuf, in0, in1);

    if let Some(pipeline) = shaders.get_or_compile(
        device,
        &pool.pipeline_layout,
        pool.format,
        &shader_key,
        shader_src,
        custom_node_id,
    ) {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(&shader_key),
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
        rp.set_pipeline(pipeline);
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);
    }

    out_tex
}
