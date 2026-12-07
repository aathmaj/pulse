use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TopUniforms {
    pub time: f32,
    pub delta_time: f32,
    pub resolution: [f32; 2],
    pub p0: [f32; 4],
    pub p1: [f32; 4],
    pub p2: [f32; 4],
}

impl Default for TopUniforms {
    fn default() -> Self {
        Self {
            time: 0.0,
            delta_time: 1.0 / 120.0,
            resolution: [1280.0, 720.0],
            p0: [0.0; 4],
            p1: [0.0; 4],
            p2: [0.0; 4],
        }
    }
}

#[derive(Clone)]
pub struct PooledTexture {
    pub texture: Arc<wgpu::Texture>,
    pub view: Arc<wgpu::TextureView>,
    pub width: u32,
    pub height: u32,
}

/// Lifetime-tracked transient `Rgba16Float` texture pool + zero-alloc uniform buffer pool.
pub struct TransientTexturePool {
    pub format: wgpu::TextureFormat,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub pipeline_layout: wgpu::PipelineLayout,
    pub compute_bind_group_layout: wgpu::BindGroupLayout,
    pub compute_pipeline_layout: wgpu::PipelineLayout,
    pub sampler: wgpu::Sampler,
    pub fallback_black: PooledTexture,

    free_list: HashMap<(u32, u32), Vec<PooledTexture>>,
    in_use: Vec<PooledTexture>,

    /// Pre-allocated uniform buffers reused every frame (zero GPU allocs per frame).
    uniform_pool: Vec<Arc<wgpu::Buffer>>,
    uniform_cursor: usize,

    /// Persistent double-buffered textures keyed by Feedback node ID.
    feedback_buffers: HashMap<u64, [PooledTexture; 2]>,
    feedback_flip: HashMap<u64, bool>,

    /// Persistent ring-buffer textures keyed by Cache/Delay node ID.
    cache_rings: HashMap<u64, VecDeque<PooledTexture>>,

    pub pool_hits: usize,
    pub pool_allocs: usize,
}

impl TransientTexturePool {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let format = wgpu::TextureFormat::Rgba16Float;

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Prism TOP Standardized BindGroupLayout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Prism TOP PipelineLayout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let compute_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Prism Compute TOP BGL"),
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
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format,
                            view_dimension: wgpu::TextureViewDimension::D2,
                        },
                        count: None,
                    },
                ],
            });

        let compute_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Prism Compute TOP PL"),
                bind_group_layouts: &[Some(&compute_bind_group_layout)],
                immediate_size: 0,
            });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Prism Linear Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let fallback_black = Self::alloc_texture(device, format, 4, 4, "Fallback Black");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Init Fallback"),
        });
        {
            let _rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Clear Fallback"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &fallback_black.view,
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
        }
        queue.submit(std::iter::once(encoder.finish()));

        Self {
            format,
            bind_group_layout,
            pipeline_layout,
            compute_bind_group_layout,
            compute_pipeline_layout,
            sampler,
            fallback_black,
            free_list: HashMap::new(),
            in_use: Vec::new(),
            uniform_pool: Vec::new(),
            uniform_cursor: 0,
            feedback_buffers: HashMap::new(),
            feedback_flip: HashMap::new(),
            cache_rings: HashMap::new(),
            pool_hits: 0,
            pool_allocs: 0,
        }
    }

    fn alloc_texture(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        label: &str,
    ) -> PooledTexture {
        let w = width.max(1);
        let h = height.max(1);
        let texture = Arc::new(device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }));
        let view = Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()));
        PooledTexture {
            texture,
            view,
            width: w,
            height: h,
        }
    }

    /// Reclaim all transient textures and reset uniform ring cursor at frame start.
    pub fn begin_frame(&mut self) {
        self.pool_hits = 0;
        self.uniform_cursor = 0;
        for tex in self.in_use.drain(..) {
            self.free_list
                .entry((tex.width, tex.height))
                .or_default()
                .push(tex);
        }
    }

    /// Acquire a pre-allocated uniform buffer and write `TopUniforms` into it (zero alloc steady-state).
    pub fn write_top_uniforms(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        uniforms: &TopUniforms,
    ) -> Arc<wgpu::Buffer> {
        if self.uniform_cursor >= self.uniform_pool.len() {
            let buf = Arc::new(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Pooled TOP Uniform"),
                size: std::mem::size_of::<TopUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.uniform_pool.push(buf);
        }
        let buf = self.uniform_pool[self.uniform_cursor].clone();
        self.uniform_cursor += 1;
        queue.write_buffer(&buf, 0, bytemuck::bytes_of(uniforms));
        buf
    }

    /// Acquire a transient `Rgba16Float` texture of the given dimensions.
    pub fn acquire(&mut self, device: &wgpu::Device, width: u32, height: u32) -> PooledTexture {
        let key = (width.max(1), height.max(1));
        if let Some(list) = self.free_list.get_mut(&key) {
            if let Some(tex) = list.pop() {
                self.pool_hits += 1;
                self.in_use.push(tex.clone());
                return tex;
            }
        }
        self.pool_allocs += 1;
        let tex = Self::alloc_texture(device, self.format, key.0, key.1, "Transient TOP");
        self.in_use.push(tex.clone());
        tex
    }

    /// Get the `(read_prev_frame, write_curr_frame)` double-buffered textures for a Feedback node.
    pub fn feedback_pair(
        &mut self,
        device: &wgpu::Device,
        node_id: u64,
        width: u32,
        height: u32,
    ) -> (PooledTexture, PooledTexture) {
        let w = width.max(1);
        let h = height.max(1);
        let needs_alloc = match self.feedback_buffers.get(&node_id) {
            Some(pair) => pair[0].width != w || pair[0].height != h,
            None => true,
        };
        if needs_alloc {
            let a = Self::alloc_texture(device, self.format, w, h, "Feedback A");
            let b = Self::alloc_texture(device, self.format, w, h, "Feedback B");
            self.feedback_buffers.insert(node_id, [a, b]);
            self.feedback_flip.insert(node_id, false);
        }
        let flip = *self.feedback_flip.get(&node_id).unwrap_or(&false);
        let pair = &self.feedback_buffers[&node_id];
        if flip {
            (pair[1].clone(), pair[0].clone())
        } else {
            (pair[0].clone(), pair[1].clone())
        }
    }

    /// Flip double-buffered feedback textures after frame evaluation.
    pub fn swap_feedback(&mut self, node_id: u64) {
        if let Some(f) = self.feedback_flip.get_mut(&node_id) {
            *f = !*f;
        }
    }

    /// Push a frame into a Cache/Delay ring buffer and return the delayed frame.
    pub fn cache_push_and_read(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        node_id: u64,
        src: Option<&PooledTexture>,
        max_frames: usize,
        delay_frames: usize,
        width: u32,
        height: u32,
    ) -> PooledTexture {
        let cap = max_frames.clamp(1, 60);
        let w = width.max(1);
        let h = height.max(1);
        let ring = self.cache_rings.entry(node_id).or_default();

        // Evict if resolution changed
        if ring.front().map(|t| t.width != w || t.height != h).unwrap_or(false) {
            ring.clear();
        }

        let dst = if ring.len() >= cap {
            ring.pop_front().unwrap()
        } else {
            Self::alloc_texture(device, self.format, w, h, "Cache Slot")
        };

        if let Some(s) = src {
            if s.width == w && s.height == h {
                encoder.copy_texture_to_texture(
                    s.texture.as_image_copy(),
                    dst.texture.as_image_copy(),
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        ring.push_back(dst);

        let idx = ring.len().saturating_sub(1 + delay_frames.min(ring.len().saturating_sub(1)));
        ring[idx].clone()
    }

    pub fn active_texture_count(&self) -> usize {
        let free: usize = self.free_list.values().map(|v| v.len()).sum();
        let cache: usize = self.cache_rings.values().map(|v| v.len()).sum();
        free + self.in_use.len() + self.feedback_buffers.len() * 2 + cache
    }

    pub fn create_bind_group(
        &self,
        device: &wgpu::Device,
        uniform_buf: &wgpu::Buffer,
        tex0: Option<&PooledTexture>,
        tex1: Option<&PooledTexture>,
    ) -> wgpu::BindGroup {
        let t0 = tex0.unwrap_or(&self.fallback_black);
        let t1 = tex1.unwrap_or(&self.fallback_black);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Prism TOP BindGroup"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&t0.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&t1.view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    pub fn create_compute_bind_group(
        &self,
        device: &wgpu::Device,
        uniform_buf: &wgpu::Buffer,
        tex0: Option<&PooledTexture>,
        tex1: Option<&PooledTexture>,
        out_tex: &PooledTexture,
    ) -> wgpu::BindGroup {
        let t0 = tex0.unwrap_or(&self.fallback_black);
        let t1 = tex1.unwrap_or(&self.fallback_black);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Prism Compute TOP BG"),
            layout: &self.compute_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&t0.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&t1.view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&out_tex.view),
                },
            ],
        })
    }
}
