pub mod audio;
pub mod midi_osc;

use crate::nodes::{LfoWaveform, MathOp, NodeKind};
use std::collections::{HashMap, VecDeque};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsrStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone)]
pub struct TriggerState {
    pub stage: AdsrStage,
    pub level: f32,
    pub prev_high: bool,
}

impl Default for TriggerState {
    fn default() -> Self {
        Self {
            stage: AdsrStage::Idle,
            level: 0.0,
            prev_high: false,
        }
    }
}

pub struct ChopRuntime {
    pub audio: audio::AudioEngine,
    pub audio_out: audio::AudioOutEngine,
    pub midi: midi_osc::MidiEngine,
    pub osc_engines: HashMap<u16, midi_osc::OscEngine>,
    pub lag_state: HashMap<u64, Vec<f32>>,
    pub trigger_state: HashMap<u64, TriggerState>,
    pub speed_state: HashMap<u64, f32>,
    pub trails: HashMap<u64, VecDeque<f32>>,
    pub mouse_state: [f32; 4], // nx, ny, lmb, rmb
    pub frame_count: u64,
}

impl ChopRuntime {
    pub fn new() -> Self {
        Self {
            audio: audio::AudioEngine::new(),
            audio_out: audio::AudioOutEngine::new(),
            midi: midi_osc::MidiEngine::new(),
            osc_engines: HashMap::new(),
            lag_state: HashMap::new(),
            trigger_state: HashMap::new(),
            speed_state: HashMap::new(),
            trails: HashMap::new(),
            mouse_state: [0.5, 0.5, 0.0, 0.0],
            frame_count: 0,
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
    input2: Option<&ChopData>,
    resolved_params: &HashMap<String, f32>,
) -> ChopData {
    if bypass {
        return input.cloned().unwrap_or_default();
    }

    let get_p = |key: &str, default: f32| -> f32 {
        resolved_params.get(key).copied().unwrap_or(default)
    };

    match kind {
        NodeKind::ConstantChop { channels } => ChopData {
            channels: channels
                .iter()
                .enumerate()
                .map(|(i, (n, v))| (n.clone(), get_p(&format!("c{i}"), *v)))
                .collect(),
        },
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
        NodeKind::AudioOutChop {
            enabled,
            base_freq,
            gain,
        } => {
            let mod_val = input.map(|c| c.first_value()).unwrap_or(0.0);
            let freq = (get_p("base_freq", *base_freq) + mod_val * 120.0).clamp(20.0, 4000.0);
            let g = get_p("gain", *gain).clamp(0.0, 0.5);
            rt.audio_out.set_params(*enabled, freq, g);
            ChopData {
                channels: vec![
                    ("freq".into(), freq),
                    ("gain".into(), if *enabled { g } else { 0.0 }),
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
        NodeKind::TriggerChop {
            threshold,
            attack,
            decay,
            sustain,
            release,
            manual_trigger,
        } => {
            let in_val = input.map(|c| c.first_value()).unwrap_or(0.0);
            let high = *manual_trigger || in_val >= get_p("threshold", *threshold);
            let st = rt.trigger_state.entry(node_id).or_default();
            if high && !st.prev_high {
                st.stage = AdsrStage::Attack;
            } else if !high && st.prev_high {
                st.stage = AdsrStage::Release;
            }
            st.prev_high = high;

            let atk = get_p("attack", *attack).max(0.005);
            let dec = get_p("decay", *decay).max(0.005);
            let sus = get_p("sustain", *sustain).clamp(0.0, 1.0);
            let rel = get_p("release", *release).max(0.005);

            match st.stage {
                AdsrStage::Idle => st.level = 0.0,
                AdsrStage::Attack => {
                    st.level += dt / atk;
                    if st.level >= 1.0 {
                        st.level = 1.0;
                        st.stage = AdsrStage::Decay;
                    }
                }
                AdsrStage::Decay => {
                    st.level -= dt / dec * (1.0 - sus).max(0.01);
                    if st.level <= sus {
                        st.level = sus;
                        st.stage = AdsrStage::Sustain;
                    }
                }
                AdsrStage::Sustain => {
                    st.level = sus;
                    if !high {
                        st.stage = AdsrStage::Release;
                    }
                }
                AdsrStage::Release => {
                    st.level -= dt / rel;
                    if st.level <= 0.0 {
                        st.level = 0.0;
                        st.stage = AdsrStage::Idle;
                    }
                }
            }
            ChopData {
                channels: vec![("env".into(), st.level)],
            }
        }
        NodeKind::SpeedChop { rate, reset } => {
            let v = input.map(|c| c.first_value()).unwrap_or(1.0);
            let acc = rt.speed_state.entry(node_id).or_insert(0.0);
            if *reset {
                *acc = 0.0;
            } else {
                *acc += v * get_p("rate", *rate) * dt;
            }
            ChopData {
                channels: vec![("speed".into(), *acc)],
            }
        }
        NodeKind::TrailChop { length } => {
            let src = input.cloned().unwrap_or_default();
            let v = src.first_value();
            let cap = (*length).clamp(16, 256) as usize;
            let q = rt.trails.entry(node_id).or_default();
            if q.len() >= cap {
                q.pop_front();
            }
            q.push_back(v);
            src
        }
        NodeKind::TimelineChop { bpm } => {
            let b = get_p("bpm", *bpm).max(1.0);
            let beat = time * (b / 60.0);
            let bar = (beat / 4.0).floor();
            ChopData {
                channels: vec![
                    ("seconds".into(), time),
                    ("frame".into(), rt.frame_count as f32),
                    ("beat".into(), beat),
                    ("bar".into(), bar),
                    ("bpm".into(), b),
                ],
            }
        }
        NodeKind::MouseChop => ChopData {
            channels: vec![
                ("nx".into(), rt.mouse_state[0]),
                ("ny".into(), rt.mouse_state[1]),
                ("lmb".into(), rt.mouse_state[2]),
                ("rmb".into(), rt.mouse_state[3]),
            ],
        },
        NodeKind::HandTrackChop { animate, speed } => {
            let t = time * get_p("speed", *speed);
            let (ax, ay, bx, by) = if *animate {
                (
                    0.56 + 0.08 * (t * 0.9).sin(),
                    0.26 + 0.06 * (t * 1.3).cos(),
                    0.42 + 0.09 * (t * 1.1).cos(),
                    0.72 + 0.07 * (t * 0.8).sin(),
                )
            } else {
                (rt.mouse_state[0], rt.mouse_state[1], 1.0 - rt.mouse_state[0], 1.0 - rt.mouse_state[1])
            };
            ChopData {
                channels: vec![
                    ("handA_x".into(), ax),
                    ("handA_y".into(), ay),
                    ("handB_x".into(), bx),
                    ("handB_y".into(), by),
                ],
            }
        }
        NodeKind::MergeChop => {
            let mut channels = input.map(|c| c.channels.clone()).unwrap_or_default();
            if let Some(b) = input2 {
                channels.extend(b.channels.clone());
            }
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
