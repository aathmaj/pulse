pub mod shaders;
pub mod webcam;

use crate::engine::shader::ShaderCache;
use crate::engine::texture_pool::{PooledTexture, TopUniforms, TransientTexturePool};
use crate::nodes::NodeKind;
use shaders::*;
use std::collections::HashMap;

pub struct ImageAssetCache {
    pub textures: HashMap<u64, (String, PooledTexture)>,
}

impl ImageAssetCache {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
        }
    }
}

pub struct WebcamUploadCache {
    pub captures: HashMap<u64, webcam::WebcamCapture>,
    pub staging_textures: HashMap<u64, PooledTexture>,
    pub images: ImageAssetCache,
}

impl WebcamUploadCache {
    pub fn new() -> Self {
        Self {
            captures: HashMap::new(),
            staging_textures: HashMap::new(),
            images: ImageAssetCache::new(),
        }
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x04],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x08],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        _ => [0x00; 7],
    }
}

fn upload_rgba8_staging(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    rgba: &[u8],
    label: &str,
) -> PooledTexture {
    let fw = width.max(1);
    let fh = height.max(1);
    let tex = std::sync::Arc::new(device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: fw,
            height: fh,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }));
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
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
    let view = std::sync::Arc::new(tex.create_view(&wgpu::TextureViewDescriptor::default()));
    PooledTexture {
        texture: tex,
        view,
        width: fw,
        height: fh,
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

    // Cache / Delay TOP
    if let NodeKind::CacheTop {
        max_frames,
        delay_frames,
    } = kind
    {
        return pool.cache_push_and_read(
            device,
            encoder,
            node_id,
            in0,
            *max_frames as usize,
            *delay_frames as usize,
            w,
            h,
        );
    }

    // Compute Shader TOP
    if let NodeKind::ComputeShader { wgsl_code } = kind {
        let out_tex = pool.acquire(device, w, h);
        let ubuf = pool.write_top_uniforms(device, queue, &uniforms);
        let bg = pool.create_compute_bind_group(device, &ubuf, in0, in1, &out_tex);
        let key = format!("compute:{node_id}");
        if let Some(pipeline) = shaders.get_or_compile_compute(
            device,
            &pool.compute_pipeline_layout,
            &key,
            wgsl_code,
            Some(node_id),
        ) {
            let mut cp = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(&key),
                timestamp_writes: None,
            });
            cp.set_pipeline(pipeline);
            cp.set_bind_group(0, &bg, &[]);
            cp.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        return out_tex;
    }

    // Feedback double-buffered TOP
    if let NodeKind::Feedback { decay, reset } = kind {
        let (prev_tex, curr_tex) = pool.feedback_pair(device, node_id, w, h);
        uniforms.p0 = [get_p("decay", *decay), if *reset { 1.0 } else { 0.0 }, 0.0, 0.0];
        let ubuf = pool.write_top_uniforms(device, queue, &uniforms);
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

    // Text TOP (CPU bitmap rasterize on text change -> GPU blit)
    if let NodeKind::TextTop {
        text,
        scale,
        pos,
        color,
    } = kind
    {
        let cache_key = format!("{text}|{scale:.2}|{:.2},{:.2}|{:?}", pos[0], pos[1], color);
        let needs_regen = webcams
            .images
            .textures
            .get(&node_id)
            .map(|(k, _)| k != &cache_key)
            .unwrap_or(true);
        if needs_regen {
            let tw = 512u32;
            let th = 288u32;
            let mut buf = vec![0u8; (tw * th * 4) as usize];
            let s = scale.clamp(1.0, 12.0) as i32;
            let start_x = (pos[0] * tw as f32) as i32;
            let start_y = (pos[1] * th as f32) as i32;
            let cr = (color[0].clamp(0.0, 1.0) * 255.0) as u8;
            let cg = (color[1].clamp(0.0, 1.0) * 255.0) as u8;
            let cb = (color[2].clamp(0.0, 1.0) * 255.0) as u8;
            let ca = (color[3].clamp(0.0, 1.0) * 255.0) as u8;

            for (ci, ch) in text.chars().enumerate() {
                let rows = glyph_5x7(ch);
                let gx0 = start_x + (ci as i32) * 6 * s;
                for (ry, bits) in rows.iter().enumerate() {
                    for rx in 0..5 {
                        if (bits >> (4 - rx)) & 1 == 1 {
                            for dy in 0..s {
                                for dx in 0..s {
                                    let px = gx0 + rx * s + dx;
                                    let py = start_y + (ry as i32) * s + dy;
                                    if px >= 0 && py >= 0 && px < tw as i32 && py < th as i32 {
                                        let idx = ((py as u32 * tw + px as u32) * 4) as usize;
                                        buf[idx] = cr;
                                        buf[idx + 1] = cg;
                                        buf[idx + 2] = cb;
                                        buf[idx + 3] = ca;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            let st = upload_rgba8_staging(device, queue, tw, th, &buf, "TextTOP Staging");
            webcams.images.textures.insert(node_id, (cache_key, st));
        }

        let out_tex = pool.acquire(device, w, h);
        let src = webcams.images.textures.get(&node_id).map(|(_, t)| t);
        let ubuf = pool.write_top_uniforms(device, queue, &uniforms);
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
                label: Some("TextTOP Blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &out_tex.view,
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
        return out_tex;
    }

    // Movie / Image File In TOP
    if let NodeKind::MovieFileIn { path } = kind {
        let needs_load = webcams
            .images
            .textures
            .get(&node_id)
            .map(|(p, _)| p != path)
            .unwrap_or(true);
        if needs_load {
            if !path.trim().is_empty() {
                if let Ok(img) = image::open(path) {
                    let rgba = img.to_rgba8();
                    let st = upload_rgba8_staging(
                        device,
                        queue,
                        rgba.width(),
                        rgba.height(),
                        rgba.as_raw(),
                        "MovieFileIn Staging",
                    );
                    webcams.images.textures.insert(node_id, (path.clone(), st));
                }
            }
        }
        let out_tex = pool.acquire(device, w, h);
        let src = webcams.images.textures.get(&node_id).map(|(_, t)| t);
        let ubuf = pool.write_top_uniforms(device, queue, &uniforms);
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
                label: Some("MovieFileIn Blit"),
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

    // Webcam In TOP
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
                    let st = upload_rgba8_staging(
                        device,
                        queue,
                        frame.width,
                        frame.height,
                        &frame.rgba,
                        "Webcam Staging",
                    );
                    webcams.staging_textures.insert(node_id, st);
                }
            }
        } else {
            webcams.captures.remove(&node_id);
        }

        let src = webcams.staging_textures.get(&node_id);
        let ubuf = pool.write_top_uniforms(device, queue, &uniforms);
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
        NodeKind::ConstantTop { color } => {
            uniforms.p0 = *color;
            ("builtin:constant".to_string(), SHADER_CONSTANT, None)
        }
        NodeKind::CircleTop {
            center,
            radius,
            softness,
            fill,
            bg,
        } => {
            uniforms.p0 = [
                get_p("cx", center[0]),
                get_p("cy", center[1]),
                get_p("radius", *radius),
                get_p("softness", *softness),
            ];
            uniforms.p1 = *fill;
            uniforms.p2 = *bg;
            ("builtin:circle".to_string(), SHADER_CIRCLE, None)
        }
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
        NodeKind::HsvAdjust {
            hue_shift,
            saturation,
            value,
        } => {
            uniforms.p0 = [
                get_p("hue", *hue_shift),
                get_p("saturation", *saturation),
                get_p("value", *value),
                0.0,
            ];
            ("builtin:hsv".to_string(), SHADER_HSV, None)
        }
        NodeKind::ChromaKey {
            key_color,
            tolerance,
            softness,
        } => {
            uniforms.p0 = [
                key_color[0],
                key_color[1],
                key_color[2],
                get_p("tolerance", *tolerance),
            ];
            uniforms.p1 = [get_p("softness", *softness), 0.0, 0.0, 0.0];
            ("builtin:chromakey".to_string(), SHADER_CHROMA_KEY, None)
        }
        NodeKind::LookupTop { strength } => {
            uniforms.p0 = [get_p("strength", *strength), 0.0, 0.0, 0.0];
            ("builtin:lookup".to_string(), SHADER_LOOKUP, None)
        }
        NodeKind::MirrorTop {
            segments,
            angle_deg,
            zoom,
        } => {
            uniforms.p0 = [
                *segments as f32,
                get_p("angle", *angle_deg),
                get_p("zoom", *zoom),
                0.0,
            ];
            ("builtin:mirror".to_string(), SHADER_MIRROR, None)
        }
        NodeKind::BlobTrack {
            threshold,
            box_scale,
            bg_mix,
        } => {
            uniforms.p0 = [
                get_p("threshold", *threshold),
                get_p("box_scale", *box_scale),
                get_p("bg_mix", *bg_mix),
                0.0,
            ];
            ("builtin:blobtrack".to_string(), SHADER_BLOB_TRACK, None)
        }
        NodeKind::CrtGlitch {
            rgb_split,
            glitch,
            scanlines,
            curvature,
        } => {
            uniforms.p0 = [
                get_p("rgb_split", *rgb_split),
                get_p("glitch", *glitch),
                get_p("scanlines", *scanlines),
                get_p("curvature", *curvature),
            ];
            ("builtin:crtglitch".to_string(), SHADER_CRT_GLITCH, None)
        }
        NodeKind::AsciiHalftone {
            density,
            contrast,
            monochrome,
        } => {
            uniforms.p0 = [
                get_p("density", *density),
                get_p("contrast", *contrast),
                if *monochrome { 1.0 } else { 0.0 },
                0.0,
            ];
            ("builtin:ascii".to_string(), SHADER_ASCII_HALFTONE, None)
        }
        NodeKind::CurlParticles {
            speed,
            turbulence,
            particle_size,
            energy,
        } => {
            uniforms.p0 = [
                get_p("speed", *speed),
                get_p("turbulence", *turbulence),
                get_p("particle_size", *particle_size),
                get_p("energy", *energy),
            ];
            ("builtin:curlparticles".to_string(), SHADER_CURL_PARTICLES, None)
        }
        NodeKind::FeatureTrack {
            threshold,
            density,
            show_lines,
            bg_mix,
        } => {
            uniforms.p0 = [
                get_p("threshold", *threshold),
                get_p("density", *density),
                if *show_lines { 1.0 } else { 0.0 },
                get_p("bg_mix", *bg_mix),
            ];
            ("builtin:featuretrack".to_string(), SHADER_FEATURE_TRACK, None)
        }
        NodeKind::QuadWarp { tl, tr, br, bl } => {
            uniforms.p0 = [
                get_p("tl_x", tl[0]),
                get_p("tl_y", tl[1]),
                get_p("tr_x", tr[0]),
                get_p("tr_y", tr[1]),
            ];
            uniforms.p1 = [
                get_p("br_x", br[0]),
                get_p("br_y", br[1]),
                get_p("bl_x", bl[0]),
                get_p("bl_y", bl[1]),
            ];
            ("builtin:quadwarp".to_string(), SHADER_QUAD_WARP, None)
        }
        NodeKind::SlitScan {
            speed,
            slices,
            stretch,
            rgb_disp,
        } => {
            uniforms.p0 = [
                get_p("speed", *speed),
                get_p("slices", *slices),
                get_p("stretch", *stretch),
                get_p("rgb_disp", *rgb_disp),
            ];
            ("builtin:slitscan".to_string(), SHADER_SLIT_SCAN, None)
        }
        NodeKind::ReactionFluid {
            swirl,
            dispersion,
            contrast,
            speed,
        } => {
            uniforms.p0 = [
                get_p("swirl", *swirl),
                get_p("dispersion", *dispersion),
                get_p("contrast", *contrast),
                get_p("speed", *speed),
            ];
            ("builtin:reactionfluid".to_string(), SHADER_REACTION_FLUID, None)
        }
        NodeKind::Constellation {
            bg_mix,
            spread,
            web_alpha,
            hand_a,
            hand_b,
        } => {
            uniforms.p0 = [
                get_p("bg_mix", *bg_mix),
                get_p("spread", *spread),
                get_p("web_alpha", *web_alpha),
                0.0,
            ];
            uniforms.p1 = [get_p("ax", hand_a[0]), get_p("ay", hand_a[1]), 0.0, 0.0];
            uniforms.p2 = [get_p("bx", hand_b[0]), get_p("by", hand_b[1]), 0.0, 0.0];
            ("builtin:constellation".to_string(), SHADER_CONSTELLATION, None)
        }
        NodeKind::AddonTop {
            op_id,
            label: _,
            wgsl_code,
            params,
        } => {
            if let Some(p) = params.get(0) { uniforms.p0[0] = get_p(&p.0, p.1); }
            if let Some(p) = params.get(1) { uniforms.p0[1] = get_p(&p.0, p.1); }
            if let Some(p) = params.get(2) { uniforms.p0[2] = get_p(&p.0, p.1); }
            if let Some(p) = params.get(3) { uniforms.p0[3] = get_p(&p.0, p.1); }
            (format!("addon:{op_id}:{node_id}"), wgsl_code.as_str(), Some(node_id))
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
        NodeKind::Out { .. } | NodeKind::MovieFileOut { .. } => {
            ("builtin:passthrough".to_string(), SHADER_PASSTHROUGH, None)
        }
        _ => ("builtin:passthrough".to_string(), SHADER_PASSTHROUGH, None),
    };

    let out_tex = pool.acquire(device, w, h);
    let ubuf = pool.write_top_uniforms(device, queue, &uniforms);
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
