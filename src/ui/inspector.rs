use crate::engine::graph::GraphEngine;
use crate::engine::project::PulseCompMacro;
use crate::nodes::{
    base_comp_input_ports, base_comp_output_ports, BlendMode, ChopDragPayload, LfoWaveform,
    MathOp, NodeData, NodeKind, ParamBinding, PinFamily, SdfCombineOp, SdfShape,
};
use egui::{Color32, Ui};
use std::collections::HashMap;

fn bound_slider(
    ui: &mut Ui,
    label: &str,
    param_key: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    bindings: &mut HashMap<String, ParamBinding>,
) {
    let (_, dropped) = ui.dnd_drop_zone::<ChopDragPayload, _>(egui::Frame::NONE, |ui| {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.add(egui::Slider::new(val, range));
            if bindings.contains_key(param_key) {
                ui.colored_label(Color32::from_rgb(56, 189, 248), "[CHOP]");
            }
        });
    });

    if let Some(payload) = dropped {
        bindings.insert(
            param_key.to_string(),
            ParamBinding {
                source_node_id: payload.source_node_id,
                channel_index: payload.channel_index,
                channel_name: payload.channel_name.clone(),
                scale: 1.0,
                offset: 0.0,
            },
        );
    }

    if let Some(b) = bindings.get_mut(param_key) {
        let mut remove = false;
        ui.indent(param_key, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(
                    Color32::from_rgb(56, 189, 248),
                    format!("← #{} ({})", b.source_node_id, b.channel_name),
                );
                ui.label("scale:");
                ui.add(egui::DragValue::new(&mut b.scale).speed(0.02));
                ui.label("off:");
                ui.add(egui::DragValue::new(&mut b.offset).speed(0.02));
                if ui.small_button("✕").clicked() {
                    remove = true;
                }
            });
        });
        if remove {
            bindings.remove(param_key);
        }
    }
}

pub fn show_inspector(ui: &mut Ui, node: &mut NodeData, engine: &GraphEngine) {
    ui.heading(format!("{} ({})", node.name, node.family().label()));
    ui.label(format!("Node ID: #{}", node.id));
    ui.separator();

    ui.horizontal(|ui| {
        ui.label("Name:");
        ui.text_edit_singleline(&mut node.name);
    });
    ui.checkbox(&mut node.bypass, "Bypass");

    if node.family() == PinFamily::Top
        || matches!(node.kind, NodeKind::RaymarchRender { .. })
    {
        ui.horizontal(|ui| {
            ui.label("Resolution:");
            if ui.small_button("640×360").clicked() {
                node.resolution = [640, 360];
            }
            if ui.small_button("1280×720").clicked() {
                node.resolution = [1280, 720];
            }
            if ui.small_button("1920×1080").clicked() {
                node.resolution = [1920, 1080];
            }
        });
    }

    ui.separator();
    ui.label("Parameters (drag any CHOP channel onto a slider to bind):");

    let bindings = &mut node.bindings;
    match &mut node.kind {
        NodeKind::ConstantTop { color } => {
            ui.color_edit_button_rgba_unmultiplied(color);
        }
        NodeKind::CircleTop {
            center,
            radius,
            softness,
            fill,
            bg,
        } => {
            bound_slider(ui, "Center X", "cx", &mut center[0], 0.0..=1.0, bindings);
            bound_slider(ui, "Center Y", "cy", &mut center[1], 0.0..=1.0, bindings);
            bound_slider(ui, "Radius", "radius", radius, 0.01..=1.0, bindings);
            bound_slider(ui, "Softness", "softness", softness, 0.001..=0.5, bindings);
            ui.horizontal(|ui| {
                ui.label("Fill:");
                ui.color_edit_button_rgba_unmultiplied(fill);
                ui.label("BG:");
                ui.color_edit_button_rgba_unmultiplied(bg);
            });
        }
        NodeKind::TextTop {
            text,
            scale,
            pos,
            color,
        } => {
            ui.text_edit_singleline(text);
            ui.add(egui::Slider::new(scale, 1.0..=12.0).text("Scale"));
            ui.add(egui::Slider::new(&mut pos[0], 0.0..=0.9).text("Pos X"));
            ui.add(egui::Slider::new(&mut pos[1], 0.0..=0.9).text("Pos Y"));
            ui.color_edit_button_rgba_unmultiplied(color);
        }
        NodeKind::MovieFileIn { path } => {
            ui.horizontal(|ui| {
                ui.text_edit_singleline(path);
                if ui.button("Browse...").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Images / GIF", &["png", "jpg", "jpeg", "bmp", "tga", "gif"])
                        .pick_file()
                    {
                        *path = p.display().to_string();
                    }
                }
            });
        }
        NodeKind::MovieFileOut {
            output_dir,
            recording,
            max_fps,
        } => {
            ui.horizontal(|ui| {
                ui.text_edit_singleline(output_dir);
                if ui.button("Folder...").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        *output_dir = p.display().to_string();
                    }
                }
            });
            ui.checkbox(recording, "Record Frame Sequence (PNG)");
            ui.add(egui::Slider::new(max_fps, 1..=60).text("Max FPS"));
        }
        NodeKind::Noise {
            scale,
            speed,
            octaves,
            seed,
            monochrome,
        } => {
            bound_slider(ui, "Scale", "scale", scale, 0.2..=20.0, bindings);
            bound_slider(ui, "Speed", "speed", speed, -5.0..=5.0, bindings);
            ui.add(egui::Slider::new(octaves, 1..=8).text("Octaves"));
            bound_slider(ui, "Seed", "seed", seed, 0.0..=100.0, bindings);
            ui.checkbox(monochrome, "Monochrome");
        }
        NodeKind::Ramp {
            angle,
            phase,
            color_a,
            color_b,
        } => {
            bound_slider(ui, "Angle", "angle", angle, 0.0..=360.0, bindings);
            bound_slider(ui, "Phase", "phase", phase, 0.0..=1.0, bindings);
            ui.horizontal(|ui| {
                ui.label("Color A:");
                ui.color_edit_button_rgba_unmultiplied(color_a);
                ui.label("Color B:");
                ui.color_edit_button_rgba_unmultiplied(color_b);
            });
        }
        NodeKind::Transform {
            translate,
            rotate_deg,
            scale,
        } => {
            bound_slider(ui, "Translate X", "tx", &mut translate[0], -1.0..=1.0, bindings);
            bound_slider(ui, "Translate Y", "ty", &mut translate[1], -1.0..=1.0, bindings);
            bound_slider(ui, "Rotate", "rotate", rotate_deg, -180.0..=180.0, bindings);
            bound_slider(ui, "Scale X", "sx", &mut scale[0], 0.1..=4.0, bindings);
            bound_slider(ui, "Scale Y", "sy", &mut scale[1], 0.1..=4.0, bindings);
        }
        NodeKind::Composite { mode, opacity } => {
            egui::ComboBox::from_label("Blend Mode")
                .selected_text(mode.name())
                .show_ui(ui, |ui| {
                    for m in BlendMode::ALL {
                        ui.selectable_value(mode, m, m.name());
                    }
                });
            bound_slider(ui, "Opacity", "opacity", opacity, 0.0..=1.0, bindings);
        }
        NodeKind::Displace { strength, midpoint } => {
            bound_slider(ui, "Strength X", "sx", &mut strength[0], -0.5..=0.5, bindings);
            bound_slider(ui, "Strength Y", "sy", &mut strength[1], -0.5..=0.5, bindings);
            bound_slider(ui, "Midpoint", "midpoint", midpoint, 0.0..=1.0, bindings);
        }
        NodeKind::Level {
            brightness,
            contrast,
            gamma,
            saturation,
        } => {
            bound_slider(ui, "Brightness", "brightness", brightness, -1.0..=1.0, bindings);
            bound_slider(ui, "Contrast", "contrast", contrast, 0.0..=3.0, bindings);
            bound_slider(ui, "Gamma", "gamma", gamma, 0.1..=3.0, bindings);
            bound_slider(ui, "Saturation", "saturation", saturation, 0.0..=3.0, bindings);
        }
        NodeKind::HsvAdjust {
            hue_shift,
            saturation,
            value,
        } => {
            bound_slider(ui, "Hue Shift", "hue", hue_shift, -1.0..=1.0, bindings);
            bound_slider(ui, "Saturation", "saturation", saturation, 0.0..=2.0, bindings);
            bound_slider(ui, "Value", "value", value, 0.0..=2.0, bindings);
        }
        NodeKind::ChromaKey {
            key_color,
            tolerance,
            softness,
        } => {
            ui.color_edit_button_rgb(key_color);
            bound_slider(ui, "Tolerance", "tolerance", tolerance, 0.0..=1.0, bindings);
            bound_slider(ui, "Softness", "softness", softness, 0.001..=0.5, bindings);
        }
        NodeKind::LookupTop { strength } => {
            bound_slider(ui, "Strength", "strength", strength, 0.0..=1.0, bindings);
        }
        NodeKind::MirrorTop {
            segments,
            angle_deg,
            zoom,
        } => {
            ui.add(egui::Slider::new(segments, 1..=24).text("Segments"));
            bound_slider(ui, "Angle", "angle", angle_deg, -180.0..=180.0, bindings);
            bound_slider(ui, "Zoom", "zoom", zoom, 0.2..=4.0, bindings);
        }
        NodeKind::BlobTrack {
            threshold,
            box_scale,
            bg_mix,
        } => {
            bound_slider(ui, "Threshold", "threshold", threshold, 0.05..=0.95, bindings);
            bound_slider(ui, "Box Scale", "box_scale", box_scale, 0.2..=1.5, bindings);
            bound_slider(ui, "BG Mix", "bg_mix", bg_mix, 0.0..=1.0, bindings);
        }
        NodeKind::CrtGlitch {
            rgb_split,
            glitch,
            scanlines,
            curvature,
        } => {
            bound_slider(ui, "RGB Split", "rgb_split", rgb_split, 0.0..=0.05, bindings);
            bound_slider(ui, "Glitch", "glitch", glitch, 0.0..=1.0, bindings);
            bound_slider(ui, "Scanlines", "scanlines", scanlines, 0.0..=1.0, bindings);
            bound_slider(ui, "Curvature", "curvature", curvature, 0.0..=0.5, bindings);
        }
        NodeKind::AsciiHalftone {
            density,
            contrast,
            monochrome,
        } => {
            bound_slider(ui, "Density", "density", density, 12.0..=140.0, bindings);
            bound_slider(ui, "Contrast", "contrast", contrast, 0.2..=3.0, bindings);
            ui.checkbox(monochrome, "Matrix Monochrome");
        }
        NodeKind::CurlParticles {
            speed,
            turbulence,
            particle_size,
            energy,
        } => {
            bound_slider(ui, "Speed", "speed", speed, 0.1..=5.0, bindings);
            bound_slider(ui, "Turbulence", "turbulence", turbulence, 0.1..=4.0, bindings);
            bound_slider(ui, "Size", "particle_size", particle_size, 0.004..=0.06, bindings);
            bound_slider(ui, "Audio Energy", "energy", energy, 0.0..=3.0, bindings);
        }
        NodeKind::FeatureTrack {
            threshold,
            density,
            show_lines,
            bg_mix,
        } => {
            bound_slider(ui, "Threshold", "threshold", threshold, 0.05..=0.95, bindings);
            bound_slider(ui, "Grid Density", "density", density, 12.0..=48.0, bindings);
            ui.checkbox(show_lines, "Connecting Lines");
            bound_slider(ui, "BG Mix", "bg_mix", bg_mix, 0.0..=1.0, bindings);
        }
        NodeKind::QuadWarp { tl, tr, br, bl } => {
            bound_slider(ui, "TL X", "tl_x", &mut tl[0], 0.0..=1.0, bindings);
            bound_slider(ui, "TL Y", "tl_y", &mut tl[1], 0.0..=1.0, bindings);
            bound_slider(ui, "TR X", "tr_x", &mut tr[0], 0.0..=1.0, bindings);
            bound_slider(ui, "TR Y", "tr_y", &mut tr[1], 0.0..=1.0, bindings);
            bound_slider(ui, "BR X", "br_x", &mut br[0], 0.0..=1.0, bindings);
            bound_slider(ui, "BR Y", "br_y", &mut br[1], 0.0..=1.0, bindings);
            bound_slider(ui, "BL X", "bl_x", &mut bl[0], 0.0..=1.0, bindings);
            bound_slider(ui, "BL Y", "bl_y", &mut bl[1], 0.0..=1.0, bindings);
        }
        NodeKind::SlitScan {
            speed,
            slices,
            stretch,
            rgb_disp,
        } => {
            bound_slider(ui, "Speed", "speed", speed, 0.0..=6.0, bindings);
            bound_slider(ui, "Slices", "slices", slices, 4.0..=120.0, bindings);
            bound_slider(ui, "Stretch", "stretch", stretch, 0.0..=0.4, bindings);
            bound_slider(ui, "RGB Disp", "rgb_disp", rgb_disp, 0.0..=0.05, bindings);
        }
        NodeKind::ReactionFluid {
            swirl,
            dispersion,
            contrast,
            speed,
        } => {
            bound_slider(ui, "Swirl", "swirl", swirl, 0.0..=8.0, bindings);
            bound_slider(ui, "Dispersion", "dispersion", dispersion, 0.0..=1.0, bindings);
            bound_slider(ui, "Contrast", "contrast", contrast, 0.5..=5.0, bindings);
            bound_slider(ui, "Speed", "speed", speed, 0.0..=4.0, bindings);
        }
        NodeKind::Constellation {
            bg_mix,
            spread,
            web_alpha,
            hand_a,
            hand_b,
        } => {
            bound_slider(ui, "BG Mix", "bg_mix", bg_mix, 0.0..=1.0, bindings);
            bound_slider(ui, "Hand Spread", "spread", spread, 0.05..=0.35, bindings);
            bound_slider(ui, "Web Alpha", "web_alpha", web_alpha, 0.0..=1.0, bindings);
            bound_slider(ui, "Hand A X", "ax", &mut hand_a[0], 0.0..=1.0, bindings);
            bound_slider(ui, "Hand A Y", "ay", &mut hand_a[1], 0.0..=1.0, bindings);
            bound_slider(ui, "Hand B X", "bx", &mut hand_b[0], 0.0..=1.0, bindings);
            bound_slider(ui, "Hand B Y", "by", &mut hand_b[1], 0.0..=1.0, bindings);
        }
        NodeKind::ParticleSim {
            count,
            turbulence,
            damping,
            attractor_strength,
            attractor_pos,
            energy,
            point_size,
        } => {
            ui.add(egui::Slider::new(count, 10_000..=1_000_000).logarithmic(true).text("Particles"));
            bound_slider(ui, "Turbulence", "turbulence", turbulence, 0.0..=5.0, bindings);
            bound_slider(ui, "Damping", "damping", damping, 0.85..=0.999, bindings);
            bound_slider(ui, "Attractor", "attractor_strength", attractor_strength, -4.0..=4.0, bindings);
            bound_slider(ui, "Attr X", "ax", &mut attractor_pos[0], 0.0..=1.0, bindings);
            bound_slider(ui, "Attr Y", "ay", &mut attractor_pos[1], 0.0..=1.0, bindings);
            bound_slider(ui, "Audio Energy", "energy", energy, 0.0..=3.0, bindings);
            bound_slider(ui, "Point Size", "point_size", point_size, 0.002..=0.03, bindings);
        }
        NodeKind::OpticalFlow {
            gain,
            smoothing,
            threshold,
        } => {
            bound_slider(ui, "Flow Gain", "gain", gain, 0.5..=30.0, bindings);
            bound_slider(ui, "Smoothing", "smoothing", smoothing, 0.002..=0.2, bindings);
            bound_slider(ui, "Threshold", "threshold", threshold, 0.0..=0.1, bindings);
        }
        NodeKind::AddonTop {
            op_id,
            label: _,
            wgsl_code,
            params,
        } => {
            ui.label(format!("Addon Op: {op_id}"));
            for (pname, pval, pmin, pmax) in params.iter_mut() {
                bound_slider(ui, pname, pname, pval, *pmin..=*pmax, bindings);
            }
            if let Some(err) = engine.shaders.shader_errors.get(&node.id) {
                ui.colored_label(Color32::from_rgb(248, 113, 113), err);
            }
            egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(wgsl_code)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(10),
                );
            });
        }
        NodeKind::Blur { radius, passes } => {
            bound_slider(ui, "Radius", "radius", radius, 0.0..=12.0, bindings);
            ui.add(egui::Slider::new(passes, 1..=4).text("Passes"));
        }
        NodeKind::Edge {
            strength,
            threshold,
        } => {
            bound_slider(ui, "Strength", "strength", strength, 0.0..=5.0, bindings);
            bound_slider(ui, "Threshold", "threshold", threshold, 0.0..=0.5, bindings);
        }
        NodeKind::Feedback { decay, reset } => {
            bound_slider(ui, "Decay", "decay", decay, 0.0..=0.999, bindings);
            ui.checkbox(reset, "Reset Feedback");
        }
        NodeKind::CacheTop {
            max_frames,
            delay_frames,
        } => {
            ui.add(egui::Slider::new(max_frames, 1..=60).text("Buffer Frames"));
            ui.add(egui::Slider::new(delay_frames, 0..=59).text("Delay Frames"));
        }
        NodeKind::Webcam {
            device_index,
            active,
        } => {
            ui.checkbox(active, "Active");
            ui.add(egui::DragValue::new(device_index).prefix("Device #"));
        }
        NodeKind::CustomShader { wgsl_code } | NodeKind::ComputeShader { wgsl_code } => {
            ui.label("Live WGSL Shader:");
            if let Some(err) = engine.shaders.shader_errors.get(&node.id) {
                ui.group(|ui| {
                    ui.colored_label(Color32::from_rgb(248, 113, 113), "Naga Compiler Error:");
                    ui.monospace(err);
                });
            } else {
                ui.colored_label(Color32::from_rgb(52, 211, 153), "WGSL Valid ✓");
            }
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(wgsl_code)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(14),
                );
            });
        }
        NodeKind::RenderTop { ambient, exposure } => {
            bound_slider(ui, "Ambient", "ambient", ambient, 0.0..=1.0, bindings);
            bound_slider(ui, "Exposure", "exposure", exposure, 0.1..=4.0, bindings);
        }
        NodeKind::Out {
            fullscreen_monitor,
            share_spout_ndi,
        } => {
            ui.checkbox(fullscreen_monitor, "Borderless Second-Monitor Fullscreen");
            ui.checkbox(share_spout_ndi, "Spout / Syphon / NDI Frame Share");
            if *share_spout_ndi {
                ui.label(format!(
                    "Streaming beacon to {} ({} frames)",
                    engine.sharing.target_addr, engine.sharing.frames_sent
                ));
            }
        }

        // CHOPs
        NodeKind::ConstantChop { channels } => {
            for (i, (name, val)) in channels.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(name).desired_width(60.0));
                    bound_slider(ui, "", &format!("c{i}"), val, -10.0..=10.0, bindings);
                });
            }
            if ui.button("+ Add Channel").clicked() {
                channels.push((format!("c{}", channels.len()), 0.0));
            }
        }
        NodeKind::AudioIn {
            gain,
            beat_threshold,
            smoothing,
        } => {
            ui.label(format!("Device: {}", engine.chop_rt.audio.active_device_name));
            bound_slider(ui, "Gain", "gain", gain, 0.1..=10.0, bindings);
            bound_slider(ui, "Beat Thresh", "beat_threshold", beat_threshold, 1.0..=3.0, bindings);
            bound_slider(ui, "Smoothing", "smoothing", smoothing, 0.0..=0.95, bindings);

            // 32-band live FFT spectrum bar graph
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 3.0, Color32::from_gray(18));
            let bw = rect.width() / 32.0;
            for (i, &val) in engine.chop_rt.audio.features.spectrum.iter().enumerate() {
                let h = (val.clamp(0.0, 1.0) * rect.height()).max(2.0);
                let r = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + i as f32 * bw + 1.0, rect.bottom() - h),
                    egui::pos2(rect.left() + (i + 1) as f32 * bw - 1.0, rect.bottom()),
                );
                ui.painter().rect_filled(r, 1.0, Color32::from_rgb(56, 189, 248));
            }
        }
        NodeKind::AudioOutChop {
            enabled,
            base_freq,
            gain,
        } => {
            ui.label(format!("Out Device: {}", engine.chop_rt.audio_out.device_name));
            ui.checkbox(enabled, "Enable Audio Synth Out");
            bound_slider(ui, "Base Freq (Hz)", "base_freq", base_freq, 40.0..=1200.0, bindings);
            bound_slider(ui, "Gain", "gain", gain, 0.0..=0.4, bindings);
        }
        NodeKind::Lfo {
            waveform,
            frequency,
            amplitude,
            offset,
            phase,
        } => {
            egui::ComboBox::from_label("Waveform")
                .selected_text(waveform.name())
                .show_ui(ui, |ui| {
                    for w in LfoWaveform::ALL {
                        ui.selectable_value(waveform, w, w.name());
                    }
                });
            bound_slider(ui, "Frequency", "frequency", frequency, 0.01..=20.0, bindings);
            bound_slider(ui, "Amplitude", "amplitude", amplitude, -5.0..=5.0, bindings);
            bound_slider(ui, "Offset", "offset", offset, -5.0..=5.0, bindings);
            bound_slider(ui, "Phase", "phase", phase, 0.0..=1.0, bindings);
        }
        NodeKind::Math {
            op,
            value,
            in_min,
            in_max,
            out_min,
            out_max,
        } => {
            egui::ComboBox::from_label("Operation")
                .selected_text(op.name())
                .show_ui(ui, |ui| {
                    for m in MathOp::ALL {
                        ui.selectable_value(op, m, m.name());
                    }
                });
            bound_slider(ui, "Value", "value", value, -10.0..=10.0, bindings);
            if *op == MathOp::Remap {
                ui.add(egui::DragValue::new(in_min).prefix("In Min: "));
                ui.add(egui::DragValue::new(in_max).prefix("In Max: "));
                ui.add(egui::DragValue::new(out_min).prefix("Out Min: "));
                ui.add(egui::DragValue::new(out_max).prefix("Out Max: "));
            }
        }
        NodeKind::Lag { attack, release } => {
            bound_slider(ui, "Attack (s)", "attack", attack, 0.005..=2.0, bindings);
            bound_slider(ui, "Release (s)", "release", release, 0.005..=2.0, bindings);
        }
        NodeKind::TriggerChop {
            threshold,
            attack,
            decay,
            sustain,
            release,
            manual_trigger,
        } => {
            *manual_trigger = ui.button("⚡ Trigger Pulse").is_pointer_button_down_on();
            bound_slider(ui, "Threshold", "threshold", threshold, 0.0..=2.0, bindings);
            bound_slider(ui, "Attack", "attack", attack, 0.005..=2.0, bindings);
            bound_slider(ui, "Decay", "decay", decay, 0.005..=2.0, bindings);
            bound_slider(ui, "Sustain", "sustain", sustain, 0.0..=1.0, bindings);
            bound_slider(ui, "Release", "release", release, 0.005..=2.0, bindings);
        }
        NodeKind::SpeedChop { rate, reset } => {
            bound_slider(ui, "Rate", "rate", rate, -10.0..=10.0, bindings);
            *reset = ui.button("Reset Integrator").clicked();
        }
        NodeKind::TrailChop { length } => {
            ui.add(egui::Slider::new(length, 16..=256).text("History Samples"));
        }
        NodeKind::TimelineChop { bpm } => {
            bound_slider(ui, "BPM", "bpm", bpm, 20.0..=240.0, bindings);
        }
        NodeKind::MouseChop | NodeKind::MergeChop | NodeKind::MergeSop => {
            ui.weak("No parameters.");
        }
        NodeKind::HandTrackChop { animate, speed } => {
            ui.checkbox(animate, "Animate Dual Hands");
            bound_slider(ui, "Speed", "speed", speed, 0.1..=4.0, bindings);
        }
        NodeKind::CopySop {
            count,
            radius,
            height_step,
            twist_deg,
        } => {
            ui.add(egui::Slider::new(count, 1..=64).text("Instance Count"));
            bound_slider(ui, "Ring Radius", "radius", radius, 0.0..=5.0, bindings);
            bound_slider(ui, "Height Step", "height_step", height_step, -0.5..=0.5, bindings);
            bound_slider(ui, "Twist (deg)", "twist_deg", twist_deg, -90.0..=90.0, bindings);
        }
        NodeKind::ChopNoise {
            frequency,
            amplitude,
            seed,
        } => {
            bound_slider(ui, "Frequency", "frequency", frequency, 0.05..=15.0, bindings);
            bound_slider(ui, "Amplitude", "amplitude", amplitude, 0.0..=5.0, bindings);
            ui.add(egui::DragValue::new(seed).prefix("Seed: "));
        }
        NodeKind::Midi {
            channel_filter,
            cc_number,
        } => {
            ui.label(format!("MIDI Port: {}", engine.chop_rt.midi.port_name));
            ui.add(egui::DragValue::new(channel_filter).range(0..=15).prefix("Channel: "));
            ui.add(egui::DragValue::new(cc_number).range(0..=127).prefix("CC #: "));
        }
        NodeKind::Osc { port, address } => {
            ui.add(egui::DragValue::new(port).prefix("UDP Port: "));
            ui.horizontal(|ui| {
                ui.label("Address:");
                ui.text_edit_singleline(address);
            });
        }

        // SOPs
        NodeKind::GridSop { size, rows, cols } => {
            bound_slider(ui, "Size X", "sx", &mut size[0], 0.2..=10.0, bindings);
            bound_slider(ui, "Size Y", "sy", &mut size[1], 0.2..=10.0, bindings);
            ui.add(egui::Slider::new(rows, 2..=64).text("Rows"));
            ui.add(egui::Slider::new(cols, 2..=64).text("Cols"));
        }
        NodeKind::SphereSop {
            radius,
            rings,
            segments,
        } => {
            bound_slider(ui, "Radius", "radius", radius, 0.1..=4.0, bindings);
            ui.add(egui::Slider::new(rings, 4..=48).text("Rings"));
            ui.add(egui::Slider::new(segments, 6..=64).text("Segments"));
        }
        NodeKind::BoxSop { size } => {
            bound_slider(ui, "Size X", "sx", &mut size[0], 0.1..=5.0, bindings);
            bound_slider(ui, "Size Y", "sy", &mut size[1], 0.1..=5.0, bindings);
            bound_slider(ui, "Size Z", "sz", &mut size[2], 0.1..=5.0, bindings);
        }
        NodeKind::TorusSop {
            major_radius,
            minor_radius,
            rings,
            segments,
        } => {
            bound_slider(ui, "Major R", "major", major_radius, 0.2..=3.0, bindings);
            bound_slider(ui, "Minor R", "minor", minor_radius, 0.05..=1.5, bindings);
            ui.add(egui::Slider::new(rings, 6..=48).text("Rings"));
            ui.add(egui::Slider::new(segments, 6..=48).text("Segments"));
        }
        NodeKind::TransformSop {
            translate,
            rotate_deg,
            scale,
        } => {
            bound_slider(ui, "TX", "tx", &mut translate[0], -5.0..=5.0, bindings);
            bound_slider(ui, "TY", "ty", &mut translate[1], -5.0..=5.0, bindings);
            bound_slider(ui, "TZ", "tz", &mut translate[2], -5.0..=5.0, bindings);
            bound_slider(ui, "RX", "rx", &mut rotate_deg[0], -180.0..=180.0, bindings);
            bound_slider(ui, "RY", "ry", &mut rotate_deg[1], -180.0..=180.0, bindings);
            bound_slider(ui, "RZ", "rz", &mut rotate_deg[2], -180.0..=180.0, bindings);
            bound_slider(ui, "SX", "sx", &mut scale[0], 0.1..=4.0, bindings);
            bound_slider(ui, "SY", "sy", &mut scale[1], 0.1..=4.0, bindings);
            bound_slider(ui, "SZ", "sz", &mut scale[2], 0.1..=4.0, bindings);
        }
        NodeKind::NoiseSop {
            amplitude,
            frequency,
            speed,
        } => {
            bound_slider(ui, "Amplitude", "amplitude", amplitude, 0.0..=2.0, bindings);
            bound_slider(ui, "Frequency", "frequency", frequency, 0.2..=12.0, bindings);
            bound_slider(ui, "Speed", "speed", speed, -5.0..=5.0, bindings);
        }
        NodeKind::SdfPrimitive {
            shape,
            position,
            size,
            color,
        } => {
            egui::ComboBox::from_label("Shape")
                .selected_text(shape.name())
                .show_ui(ui, |ui| {
                    for s in SdfShape::ALL {
                        ui.selectable_value(shape, s, s.name());
                    }
                });
            bound_slider(ui, "Pos X", "px", &mut position[0], -3.0..=3.0, bindings);
            bound_slider(ui, "Pos Y", "py", &mut position[1], -3.0..=3.0, bindings);
            bound_slider(ui, "Pos Z", "pz", &mut position[2], -3.0..=3.0, bindings);
            bound_slider(ui, "Size X", "sx", &mut size[0], 0.05..=2.5, bindings);
            bound_slider(ui, "Size Y", "sy", &mut size[1], 0.05..=2.5, bindings);
            bound_slider(ui, "Size Z", "sz", &mut size[2], 0.05..=2.5, bindings);
            ui.color_edit_button_rgb(color);
        }
        NodeKind::SdfCombine { op, smooth_k } => {
            egui::ComboBox::from_label("CSG Op")
                .selected_text(op.name())
                .show_ui(ui, |ui| {
                    for o in SdfCombineOp::ALL {
                        ui.selectable_value(op, o, o.name());
                    }
                });
            bound_slider(ui, "Smooth K", "smooth_k", smooth_k, 0.01..=1.5, bindings);
        }
        NodeKind::MeshGen {
            subdivisions,
            radius,
            twist,
            instance_count,
        } => {
            ui.add(egui::Slider::new(subdivisions, 4..=64).text("Subdivisions"));
            bound_slider(ui, "Radius", "radius", radius, 0.2..=3.0, bindings);
            bound_slider(ui, "Twist", "twist", twist, 0.0..=6.0, bindings);
            ui.add(egui::Slider::new(instance_count, 1..=16).text("Instances"));
        }
        NodeKind::Camera {
            position,
            target,
            fov_deg,
        } => {
            bound_slider(ui, "Cam X", "px", &mut position[0], -8.0..=8.0, bindings);
            bound_slider(ui, "Cam Y", "py", &mut position[1], -8.0..=8.0, bindings);
            bound_slider(ui, "Cam Z", "pz", &mut position[2], 0.5..=12.0, bindings);
            bound_slider(ui, "FOV", "fov", fov_deg, 15.0..=110.0, bindings);
            ui.horizontal(|ui| {
                ui.label("Target:");
                ui.add(egui::DragValue::new(&mut target[0]).speed(0.05));
                ui.add(egui::DragValue::new(&mut target[1]).speed(0.05));
                ui.add(egui::DragValue::new(&mut target[2]).speed(0.05));
            });
        }
        NodeKind::Light {
            direction,
            color,
            intensity,
        } => {
            ui.horizontal(|ui| {
                ui.label("Dir:");
                ui.add(egui::DragValue::new(&mut direction[0]).speed(0.05));
                ui.add(egui::DragValue::new(&mut direction[1]).speed(0.05));
                ui.add(egui::DragValue::new(&mut direction[2]).speed(0.05));
            });
            ui.color_edit_button_rgb(color);
            bound_slider(ui, "Intensity", "intensity", intensity, 0.0..=4.0, bindings);
        }
        NodeKind::RaymarchRender {
            max_steps,
            ambient,
            glow,
        } => {
            ui.add(egui::Slider::new(max_steps, 16..=128).text("Max Steps"));
            bound_slider(ui, "Ambient", "ambient", ambient, 0.0..=1.0, bindings);
            bound_slider(ui, "Glow", "glow", glow, 0.0..=2.0, bindings);
        }

        // MATs
        NodeKind::PbrMat {
            base_color,
            metallic,
            roughness,
            emissive,
        } => {
            ui.color_edit_button_rgba_unmultiplied(base_color);
            bound_slider(ui, "Metallic", "metallic", metallic, 0.0..=1.0, bindings);
            bound_slider(ui, "Roughness", "roughness", roughness, 0.05..=1.0, bindings);
            ui.horizontal(|ui| {
                ui.label("Emissive:");
                ui.color_edit_button_rgb(emissive);
            });
        }
        NodeKind::WireframeMat { color, shininess } => {
            ui.color_edit_button_rgba_unmultiplied(color);
            bound_slider(ui, "Shininess", "shininess", shininess, 1.0..=128.0, bindings);
        }

        // DATs
        NodeKind::Table { rows } => {
            for (r_idx, row) in rows.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{r_idx}:"));
                    for cell in row.iter_mut() {
                        ui.add(egui::TextEdit::singleline(cell).desired_width(70.0));
                    }
                });
            }
            if ui.button("+ Add Row").clicked() {
                rows.push(vec!["key".into(), "0.0".into()]);
            }
        }
        NodeKind::JsonParser {
            raw_json,
            query_key,
        } => {
            ui.horizontal(|ui| {
                ui.label("Query Key:");
                ui.text_edit_singleline(query_key);
            });
            ui.add(
                egui::TextEdit::multiline(raw_json)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(6),
            );
        }
        NodeKind::Text { content } => {
            ui.add(
                egui::TextEdit::multiline(content)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(8),
            );
        }
        NodeKind::RhaiScript { script } | NodeKind::ExecuteDat { script, .. } => {
            if let Some(err) = engine.dat_rt.errors.get(&node.id) {
                ui.colored_label(Color32::from_rgb(248, 113, 113), err);
            }
            ui.add(
                egui::TextEdit::multiline(script)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(8),
            );
        }
        NodeKind::EvaluateDat { expression } => {
            ui.text_edit_singleline(expression);
        }

        // COMPs
        NodeKind::GeometryComp {
            translate,
            rotate_deg,
            scale,
        } => {
            bound_slider(ui, "TX", "tx", &mut translate[0], -5.0..=5.0, bindings);
            bound_slider(ui, "TY", "ty", &mut translate[1], -5.0..=5.0, bindings);
            bound_slider(ui, "TZ", "tz", &mut translate[2], -5.0..=5.0, bindings);
            bound_slider(ui, "RX", "rx", &mut rotate_deg[0], -180.0..=180.0, bindings);
            bound_slider(ui, "RY", "ry", &mut rotate_deg[1], -180.0..=180.0, bindings);
            bound_slider(ui, "RZ", "rz", &mut rotate_deg[2], -180.0..=180.0, bindings);
            bound_slider(ui, "SX", "sx", &mut scale[0], 0.1..=4.0, bindings);
            bound_slider(ui, "SY", "sy", &mut scale[1], 0.1..=4.0, bindings);
            bound_slider(ui, "SZ", "sz", &mut scale[2], 0.1..=4.0, bindings);
        }
        NodeKind::WindowComp {
            title,
            borderless,
            perform_mode,
        } => {
            ui.text_edit_singleline(title);
            ui.checkbox(borderless, "Borderless");
            ui.checkbox(perform_mode, "Perform Mode");
        }
        NodeKind::BaseComp {
            label,
            notes,
            subnetwork,
        } => {
            ui.horizontal(|ui| {
                ui.label("Label:");
                ui.text_edit_singleline(label);
            });
            ui.text_edit_multiline(notes);
            ui.separator();

            let in_ports = base_comp_input_ports(subnetwork);
            let out_ports = base_comp_output_ports(subnetwork);
            ui.label(format!(
                "Subnetwork: {} nodes | {} in ports | {} out ports",
                subnetwork.node_ids().count(),
                in_ports.len(),
                out_ports.len()
            ));

            ui.horizontal(|ui| {
                if ui.button("💾 Save Macro...").clicked() {
                    let default_name = format!(
                        "{}.pulse-comp.json",
                        label.to_lowercase().replace(' ', "_")
                    );
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Pulse Macro", &["pulse-comp.json", "json"])
                        .set_directory("macros")
                        .set_file_name(&default_name)
                        .save_file()
                    {
                        let m = PulseCompMacro {
                            version: "0.5.0".into(),
                            label: label.clone(),
                            notes: notes.clone(),
                            subnetwork: (**subnetwork).clone(),
                        };
                        let _ = m.save_to_path(&p);
                    }
                }
                if ui.button("📂 Load Macro...").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Pulse Macro", &["pulse-comp.json", "json"])
                        .pick_file()
                    {
                        if let Ok(m) = PulseCompMacro::load_from_path(&p) {
                            *label = m.label;
                            *notes = m.notes;
                            **subnetwork = m.subnetwork;
                        }
                    }
                }
            });
        }
        NodeKind::InTop { port_index, label }
        | NodeKind::OutTop { port_index, label }
        | NodeKind::InChop { port_index, label }
        | NodeKind::OutChop { port_index, label }
        | NodeKind::InSop { port_index, label }
        | NodeKind::OutSop { port_index, label } => {
            ui.horizontal(|ui| {
                ui.label("Port Label:");
                ui.text_edit_singleline(label);
            });
            ui.add(egui::DragValue::new(port_index).range(0..=32).prefix("Port Index: "));
        }
    }
}
