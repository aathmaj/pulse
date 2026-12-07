pub mod audio;
pub mod midi_osc;

use crate::nodes::{LfoWaveform, MathOp, NodeKind};
use std::collections::HashMap;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Default)]
pub struct ChopData {
    pub channels: Vec<(String, f32)>,
}

impl ChopData {
    pub fn first_value(&self) -> f32 {
        self.channels.first().map(|(_, v)| *v).unwrap_or(0.0)
    }
}

pub struct ChopRuntime {
    pub audio: audio::AudioEngine,
    pub midi: midi_osc::MidiEngine,
    pub osc_engines: HashMap<u16, midi_osc::OscEngine>,
    pub lag_state: HashMap<u64, Vec<f32>>,
}

impl ChopRuntime {
    pub fn new() -> Self {
        Self {
            audio: audio::AudioEngine::new(),
            midi: midi_osc::MidiEngine::new(),
            osc_engines: HashMap::new(),
            lag_state: HashMap::new(),
        }
    }

    pub fn poll_io(&mut self) {
        self.midi.poll();
        for osc in self.osc_engines.values_mut() {
            osc.poll();
        }
    }
}

pub fn evaluate_chop_node(
    rt: &mut ChopRuntime,
    node_id: u64,
    kind: &NodeKind,
    bypass: bool,
    time: f32,
    dt: f32,
    input: Option<&ChopData>,
    resolved_params: &HashMap<String, f32>,
) -> ChopData {
    if bypass {
        return input.cloned().unwrap_or_default();
    }

    let get_p = |key: &str, default: f32| -> f32 {
        resolved_params.get(key).copied().unwrap_or(default)
    };

    match kind {
        NodeKind::AudioIn {
            gain,
            beat_threshold,
            smoothing,
        } => {
            rt.audio.update(
                get_p("gain", *gain),
                get_p("beat_threshold", *beat_threshold),
                get_p("smoothing", *smoothing),
            );
            let f = &rt.audio.features;
            ChopData {
                channels: vec![
                    ("level".into(), f.level),
                    ("bass".into(), f.bass),
                    ("mid".into(), f.mid),
                    ("high".into(), f.high),
                    ("beat".into(), f.beat),
                ],
            }
        }
        NodeKind::Lfo {
            waveform,
            frequency,
            amplitude,
            offset,
            phase,
        } => {
            let freq = get_p("frequency", *frequency);
            let amp = get_p("amplitude", *amplitude);
            let off = get_p("offset", *offset);
            let ph = get_p("phase", *phase);
            let t = (time * freq + ph).fract();
            let raw = match waveform {
                LfoWaveform::Sine => (t * TAU).sin(),
                LfoWaveform::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
                LfoWaveform::Saw => 2.0 * t - 1.0,
                LfoWaveform::Square => if t < 0.5 { 1.0 } else { -1.0 },
                LfoWaveform::Pulse => if t < 0.15 { 1.0 } else { 0.0 },
            };
            ChopData {
                channels: vec![("lfo".into(), raw * amp + off)],
            }
        }
        NodeKind::Math {
            op,
            value,
            in_min,
            in_max,
            out_min,
            out_max,
        } => {
            let src = input.cloned().unwrap_or_default();
            let v = get_p("value", *value);
            let channels = src
                .channels
                .into_iter()
                .map(|(name, x)| {
                    let y = match op {
                        MathOp::Add => x + v,
                        MathOp::Multiply => x * v,
                        MathOp::Abs => x.abs(),
                        MathOp::Remap => {
                            let denom = (in_max - in_min).abs().max(1e-5);
                            let t = (x - in_min) / denom;
                            out_min + t * (out_max - out_min)
                        }
                        MathOp::Clamp01 => x.clamp(0.0, 1.0),
                        MathOp::Sin => (x * v).sin(),
                    };
                    (name, y)
                })
                .collect();
            ChopData { channels }
        }
        NodeKind::Lag { attack, release } => {
            let src = input.cloned().unwrap_or_default();
            let atk = get_p("attack", *attack).max(0.001);
            let rel = get_p("release", *release).max(0.001);
            let state = rt
                .lag_state
                .entry(node_id)
                .or_insert_with(|| vec![0.0; src.channels.len()]);
            if state.len() != src.channels.len() {
                state.resize(src.channels.len(), 0.0);
            }
            let channels = src
                .channels
                .into_iter()
                .enumerate()
                .map(|(i, (name, target))| {
                    let prev = state[i];
                    let tc = if target > prev { atk } else { rel };
                    let alpha = (dt / tc).clamp(0.0, 1.0);
                    let next = prev + (target - prev) * alpha;
                    state[i] = next;
                    (name, next)
                })
                .collect();
            ChopData { channels }
        }
        NodeKind::ChopNoise {
            frequency,
            amplitude,
            seed,
        } => {
            let freq = get_p("frequency", *frequency);
            let amp = get_p("amplitude", *amplitude);
            let t = time * freq + *seed * 17.3;
            let n = ((t * 1.13).sin() * 0.5 + (t * 2.71).cos() * 0.35 + (t * 5.19).sin() * 0.15)
                * amp;
            ChopData {
                channels: vec![("noise".into(), n)],
            }
        }
        NodeKind::Midi {
            channel_filter,
            cc_number,
        } => {
            let ch = (*channel_filter).clamp(0, 15) as u8;
            let cc_val = rt
                .midi
                .values
                .get(&(ch, *cc_number))
                .copied()
                .unwrap_or(0.0);
            ChopData {
                channels: vec![
                    (format!("cc{cc_number}"), cc_val),
                    ("note".into(), rt.midi.last_note),
                ],
            }
        }
        NodeKind::Osc { port, address } => {
            if !rt.osc_engines.contains_key(port) {
                rt.osc_engines
                    .insert(*port, midi_osc::OscEngine::start(*port));
            }
            let vals = rt
                .osc_engines
                .get(port)
                .and_then(|e| e.values.get(address))
                .cloned()
                .unwrap_or_else(|| vec![0.0]);
            let channels = vals
                .into_iter()
                .enumerate()
                .map(|(i, v)| (format!("osc{i}"), v))
                .collect();
            ChopData { channels }
        }
        _ => ChopData::default(),
    }
}
