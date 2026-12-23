use crate::engine::texture_pool::PooledTexture;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::thread;

pub struct AnimatedMedia {
    pub path: String,
    pub frames: Vec<(u32, u32, Vec<u8>, f32)>, // (w, h, rgba, delay_sec)
    pub current_idx: usize,
    pub accum_sec: f32,
    pub tex: Option<PooledTexture>,
}

pub struct MediaCache {
    pub items: HashMap<u64, AnimatedMedia>,
}

impl MediaCache {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
        }
    }

    pub fn load_or_advance(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        node_id: u64,
        path_str: &str,
        dt: f32,
        upload_fn: fn(&wgpu::Device, &wgpu::Queue, u32, u32, &[u8], &str) -> PooledTexture,
    ) -> Option<&PooledTexture> {
        if path_str.trim().is_empty() {
            return None;
        }
        let needs_load = self
            .items
            .get(&node_id)
            .map(|m| m.path != path_str)
            .unwrap_or(true);

        if needs_load {
            let p = Path::new(path_str);
            let mut frames = Vec::new();
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();

            if p.is_dir() {
                // Image sequence directory
                if let Ok(rd) = std::fs::read_dir(p) {
                    let mut paths: Vec<PathBuf> = rd
                        .flatten()
                        .map(|e| e.path())
                        .filter(|fp| fp.is_file())
                        .collect();
                    paths.sort();
                    for fp in paths.into_iter().take(240) {
                        if let Ok(img) = image::open(&fp) {
                            let rgba = img.to_rgba8();
                            frames.push((
                                rgba.width(),
                                rgba.height(),
                                rgba.into_raw(),
                                1.0 / 30.0,
                            ));
                        }
                    }
                }
            } else if ext == "gif" {
                if let Ok(file) = std::fs::File::open(p) {
                    use image::AnimationDecoder;
                    if let Ok(decoder) =
                        image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file))
                    {
                        if let Ok(decoded) = decoder.into_frames().collect_frames() {
                            for fr in decoded {
                                let (num, den) = fr.delay().numer_denom_ms();
                                let delay = ((num as f32 / den.max(1) as f32) / 1000.0).max(0.016);
                                let buf = fr.into_buffer();
                                frames.push((buf.width(), buf.height(), buf.into_raw(), delay));
                            }
                        }
                    }
                }
            } else if matches!(ext.as_str(), "mp4" | "mov" | "webm" | "mkv" | "avi") {
                #[cfg(feature = "video")]
                {
                    if let Ok(decoded) = decode_video_frames_ffmpeg(p, 300) {
                        frames = decoded;
                    }
                }
                #[cfg(not(feature = "video"))]
                {
                    log::warn!("Video file '{}' requires `--features video` (ffmpeg-next).", p.display());
                }
            } else if let Ok(img) = image::open(p) {
                let rgba = img.to_rgba8();
                frames.push((rgba.width(), rgba.height(), rgba.into_raw(), 1.0));
            }

            let tex = frames
                .first()
                .map(|(w, h, data, _)| upload_fn(device, queue, *w, *h, data, "MovieFileIn"));
            self.items.insert(
                node_id,
                AnimatedMedia {
                    path: path_str.to_string(),
                    frames,
                    current_idx: 0,
                    accum_sec: 0.0,
                    tex,
                },
            );
        }

        let item = self.items.get_mut(&node_id)?;
        if item.frames.len() > 1 {
            item.accum_sec += dt;
            let delay = item.frames[item.current_idx].3;
            if item.accum_sec >= delay {
                item.accum_sec -= delay;
                item.current_idx = (item.current_idx + 1) % item.frames.len();
                let (w, h, ref data, _) = item.frames[item.current_idx];
                item.tex = Some(upload_fn(device, queue, w, h, data, "MovieFileIn Anim"));
            }
        }
        item.tex.as_ref()
    }
}

#[cfg(feature = "video")]
fn decode_video_frames_ffmpeg(
    path: &Path,
    max_frames: usize,
) -> Result<Vec<(u32, u32, Vec<u8>, f32)>, String> {
    ffmpeg_next::init().map_err(|e| e.to_string())?;
    let mut ictx = ffmpeg_next::format::input(path).map_err(|e| e.to_string())?;
    let input = ictx
        .streams()
        .best(ffmpeg_next::media::Type::Video)
        .ok_or_else(|| "No video stream".to_string())?;
    let stream_idx = input.index();
    let fps_r = input.avg_frame_rate();
    let delay = if fps_r.numerator() > 0 && fps_r.denominator() > 0 {
        fps_r.denominator() as f32 / fps_r.numerator() as f32
    } else {
        1.0 / 30.0
    };
    let ctx_dec =
        ffmpeg_next::codec::context::Context::from_parameters(input.parameters())
            .map_err(|e| e.to_string())?;
    let mut decoder = ctx_dec.decoder().video().map_err(|e| e.to_string())?;
    let mut scaler = ffmpeg_next::software::scaling::Context::get(
        decoder.format(),
        decoder.width(),
        decoder.height(),
        ffmpeg_next::format::Pixel::RGBA,
        decoder.width(),
        decoder.height(),
        ffmpeg_next::software::scaling::Flags::BILINEAR,
    )
    .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    let mut decoded = ffmpeg_next::util::frame::video::Video::empty();
    let mut rgb = ffmpeg_next::util::frame::video::Video::empty();

    for (stream, packet) in ictx.packets() {
        if stream.index() != stream_idx {
            continue;
        }
        if decoder.send_packet(&packet).is_ok() {
            while decoder.receive_frame(&mut decoded).is_ok() {
                if scaler.run(&decoded, &mut rgb).is_ok() {
                    out.push((rgb.width(), rgb.height(), rgb.data(0).to_vec(), delay));
                    if out.len() >= max_frames {
                        return Ok(out);
                    }
                }
            }
        }
    }
    Ok(out)
}

pub struct RecordedFrame {
    pub width: u32,
    pub height: u32,
    pub padded_bytes_per_row: u32,
    pub data: Vec<u8>,
}

struct RecorderChannel {
    tx: mpsc::SyncSender<RecordedFrame>,
    _stop: Arc<AtomicBool>,
    output_dir: String,
}

pub struct AsyncRecorderState {
    pub rgba8_tex: PooledTexture,
    pub staging_buf: wgpu::Buffer,
    pub mapped_ready: Arc<AtomicBool>,
    pub mapping_in_flight: bool,
    pub needs_map: bool,
    pub padded_bpr: u32,
    pub width: u32,
    pub height: u32,
    pub accum_sec: f32,
    pub frame_num: u64,
}

pub struct VideoRecorderCache {
    pub states: HashMap<u64, AsyncRecorderState>,
    writers: HashMap<u64, RecorderChannel>,
}

impl VideoRecorderCache {
    pub fn new() -> Self {
        Self {
            states: HashMap::new(),
            writers: HashMap::new(),
        }
    }

    pub fn ensure_writer(&mut self, node_id: u64, output_dir: &str) -> &mpsc::SyncSender<RecordedFrame> {
        let needs_new = self
            .writers
            .get(&node_id)
            .map(|w| w.output_dir != output_dir)
            .unwrap_or(true);
        if needs_new {
            let (tx, rx) = mpsc::sync_channel::<RecordedFrame>(8);
            let stop = Arc::new(AtomicBool::new(false));
            let dir = PathBuf::from(if output_dir.trim().is_empty() {
                "recordings"
            } else {
                output_dir
            });
            thread::spawn(move || {
                let _ = std::fs::create_dir_all(&dir);
                let mut idx = 0u64;
                while let Ok(fr) = rx.recv() {
                    let row_bytes = (fr.width * 4) as usize;
                    let mut tight = Vec::with_capacity(row_bytes * fr.height as usize);
                    for y in 0..fr.height as usize {
                        let start = y * fr.padded_bytes_per_row as usize;
                        tight.extend_from_slice(&fr.data[start..start + row_bytes]);
                    }
                    let out_path = dir.join(format!("frame_{idx:06}.png"));
                    let _ = image::save_buffer(
                        &out_path,
                        &tight,
                        fr.width,
                        fr.height,
                        image::ColorType::Rgba8,
                    );
                    idx += 1;
                }
            });
            self.writers.insert(
                node_id,
                RecorderChannel {
                    tx,
                    _stop: stop,
                    output_dir: output_dir.to_string(),
                },
            );
        }
        &self.writers[&node_id].tx
    }

    pub fn arm_pending_maps(&mut self) {
        for st in self.states.values_mut() {
            if st.needs_map {
                st.needs_map = false;
                st.mapping_in_flight = true;
                let ready = st.mapped_ready.clone();
                st.staging_buf
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |res| {
                        if res.is_ok() {
                            ready.store(true, Ordering::Release);
                        }
                    });
            }
        }
    }
}
