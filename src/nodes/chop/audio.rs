use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::{traits::*, HeapRb};
use rustfft::{num_complex::Complex, FftPlanner};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc,
};

const FFT_SIZE: usize = 512;

pub struct AudioFeatures {
    pub level: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub beat: f32,
    pub spectrum: [f32; 32],
}

impl Default for AudioFeatures {
    fn default() -> Self {
        Self {
            level: 0.0,
            bass: 0.0,
            mid: 0.0,
            high: 0.0,
            beat: 0.0,
            spectrum: [0.0; 32],
        }
    }
}

pub struct AudioEngine {
    consumer: ringbuf::HeapCons<f32>,
    _stream: Option<cpal::Stream>,
    window: Vec<f32>,
    fft: Arc<dyn rustfft::Fft<f32>>,
    fft_buf: Vec<Complex<f32>>,
    prev_bass: f32,
    avg_energy: f32,
    pub features: AudioFeatures,
    pub active_device_name: String,
}

impl AudioEngine {
    pub fn new() -> Self {
        let rb = HeapRb::<f32>::new(8192);
        let (mut producer, consumer) = rb.split();

        let mut active_device_name = "None (Simulated)".to_string();
        let stream = (|| -> Option<cpal::Stream> {
            let host = cpal::default_host();
            let device = host.default_input_device()?;
            if let Ok(name) = device.name() {
                active_device_name = name;
            }
            let config = device.default_input_config().ok()?;
            let channels = config.channels() as usize;
            let err_fn = |err| log::warn!("Audio input stream error: {err}");

            let stream = match config.sample_format() {
                cpal::SampleFormat::F32 => device.build_input_stream(
                    &config.into(),
                    move |data: &[f32], _| {
                        for frame in data.chunks(channels.max(1)) {
                            let _ = producer.try_push(frame[0]);
                        }
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_input_stream(
                    &config.into(),
                    move |data: &[i16], _| {
                        for frame in data.chunks(channels.max(1)) {
                            let _ = producer.try_push(frame[0] as f32 / 32768.0);
                        }
                    },
                    err_fn,
                    None,
                ),
                _ => return None,
            }
            .ok()?;

            stream.play().ok()?;
            Some(stream)
        })();

        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        Self {
            consumer,
            _stream: stream,
            window: vec![0.0; FFT_SIZE],
            fft,
            fft_buf: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            prev_bass: 0.0,
            avg_energy: 0.01,
            features: AudioFeatures::default(),
            active_device_name,
        }
    }

    pub fn update(&mut self, gain: f32, beat_threshold: f32, smoothing: f32) {
        let mut new_samples = Vec::new();
        while let Some(s) = self.consumer.try_pop() {
            new_samples.push(s * gain);
        }

        if !new_samples.is_empty() {
            let n = new_samples.len().min(FFT_SIZE);
            self.window.rotate_left(n);
            let start = FFT_SIZE - n;
            self.window[start..].copy_from_slice(&new_samples[new_samples.len() - n..]);
        }

        let mut rms_acc = 0.0f32;
        for (i, &s) in self.window.iter().enumerate() {
            rms_acc += s * s;
            let hann = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / FFT_SIZE as f32).cos());
            self.fft_buf[i] = Complex::new(s * hann, 0.0);
        }
        let rms = (rms_acc / FFT_SIZE as f32).sqrt();

        self.fft.process(&mut self.fft_buf);

        let mag = |bin: usize| -> f32 {
            (self.fft_buf[bin].norm() / (FFT_SIZE as f32 * 0.25)).min(2.0)
        };

        let bass: f32 = (1..8).map(&mag).sum::<f32>() / 7.0;
        let mid: f32 = (8..40).map(&mag).sum::<f32>() / 32.0;
        let high: f32 = (40..128).map(&mag).sum::<f32>() / 88.0;

        let alpha = 1.0 - smoothing.clamp(0.0, 0.98);
        self.features.level = self.features.level * (1.0 - alpha) + rms * alpha;
        self.features.bass = self.features.bass * (1.0 - alpha) + bass * alpha;
        self.features.mid = self.features.mid * (1.0 - alpha) + mid * alpha;
        self.features.high = self.features.high * (1.0 - alpha) + high * alpha;

        self.avg_energy = self.avg_energy * 0.96 + bass * 0.04;
        let onset = (bass - self.prev_bass).max(0.0);
        self.prev_bass = bass;

        if bass > self.avg_energy * beat_threshold && onset > 0.02 {
            self.features.beat = 1.0;
        } else {
            self.features.beat *= 0.85;
        }

        for i in 0..32 {
            let b0 = 1 + i * 4;
            let val: f32 = (b0..(b0 + 4).min(FFT_SIZE / 2)).map(&mag).sum::<f32>() / 4.0;
            self.features.spectrum[i] = self.features.spectrum[i] * 0.7 + val * 0.3;
        }
    }
}

/// Lock-free real-time audio synthesizer output stream (`cpal`).
pub struct AudioOutEngine {
    _stream: Option<cpal::Stream>,
    enabled: Arc<AtomicBool>,
    freq_bits: Arc<AtomicU32>,
    gain_bits: Arc<AtomicU32>,
    pub device_name: String,
}

impl AudioOutEngine {
    pub fn new() -> Self {
        let enabled = Arc::new(AtomicBool::new(false));
        let freq_bits = Arc::new(AtomicU32::new(220.0f32.to_bits()));
        let gain_bits = Arc::new(AtomicU32::new(0.15f32.to_bits()));

        let en_c = enabled.clone();
        let fr_c = freq_bits.clone();
        let gn_c = gain_bits.clone();
        let mut device_name = "None".to_string();

        let stream = (|| -> Option<cpal::Stream> {
            let host = cpal::default_host();
            let device = host.default_output_device()?;
            if let Ok(name) = device.name() {
                device_name = name;
            }
            let config = device.default_output_config().ok()?;
            let sr = config.sample_rate().0 as f32;
            let channels = config.channels() as usize;
            let mut phase = 0.0f32;
            let err_fn = |err| log::warn!("Audio output stream error: {err}");

            let stream = match config.sample_format() {
                cpal::SampleFormat::F32 => device.build_output_stream(
                    &config.into(),
                    move |data: &mut [f32], _| {
                        let on = en_c.load(Ordering::Relaxed);
                        let freq = f32::from_bits(fr_c.load(Ordering::Relaxed)).clamp(20.0, 4000.0);
                        let gain = f32::from_bits(gn_c.load(Ordering::Relaxed)).clamp(0.0, 0.5);
                        let step = freq / sr.max(1.0);
                        for frame in data.chunks_mut(channels.max(1)) {
                            let s = if on {
                                (phase * std::f32::consts::TAU).sin() * gain
                            } else {
                                0.0
                            };
                            phase = (phase + step).fract();
                            for ch in frame {
                                *ch = s;
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                _ => return None,
            }
            .ok()?;

            stream.play().ok()?;
            Some(stream)
        })();

        Self {
            _stream: stream,
            enabled,
            freq_bits,
            gain_bits,
            device_name,
        }
    }

    pub fn set_params(&self, on: bool, freq: f32, gain: f32) {
        self.enabled.store(on, Ordering::Relaxed);
        self.freq_bits.store(freq.to_bits(), Ordering::Relaxed);
        self.gain_bits.store(gain.to_bits(), Ordering::Relaxed);
    }
}
