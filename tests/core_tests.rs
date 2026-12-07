use prism_studio::engine::project::{build_preset, PresetKind, ProjectFile};
use prism_studio::engine::shader::{validate_wgsl, TOP_PREAMBLE};
use prism_studio::nodes::chop::{evaluate_chop_node, ChopRuntime};
use prism_studio::nodes::dat::{evaluate_dat_node, DatRuntime};
use prism_studio::nodes::sop::shaders::SHADER_RAYMARCH;
use prism_studio::nodes::top::shaders::*;
use prism_studio::nodes::{LfoWaveform, MathOp, NodeKind};
use std::collections::HashMap;

#[test]
fn all_builtin_wgsl_shaders_validate_with_naga() {
    let shaders = [
        ("passthrough", SHADER_PASSTHROUGH),
        ("noise", SHADER_NOISE),
        ("ramp", SHADER_RAMP),
        ("transform", SHADER_TRANSFORM),
        ("composite", SHADER_COMPOSITE),
        ("displace", SHADER_DISPLACE),
        ("level", SHADER_LEVEL),
        ("blur", SHADER_BLUR),
        ("edge", SHADER_EDGE),
        ("feedback", SHADER_FEEDBACK),
        ("default_custom", &NodeKind::default_custom_wgsl()),
    ];

    for (name, body) in shaders {
        let full = format!("{TOP_PREAMBLE}\n{body}");
        assert!(
            validate_wgsl(&full).is_ok(),
            "Shader {name} failed naga validation: {:?}",
            validate_wgsl(&full)
        );
    }

    assert!(
        validate_wgsl(SHADER_RAYMARCH).is_ok(),
        "Raymarch shader failed naga validation: {:?}",
        validate_wgsl(SHADER_RAYMARCH)
    );
}

#[test]
fn invalid_custom_wgsl_returns_error_without_panic() {
    let bad = format!("{TOP_PREAMBLE}\n@fragment fn fs_main() -> broken_type {{ return 123; }}");
    let res = validate_wgsl(&bad);
    assert!(res.is_err());
}

#[test]
fn presets_serialize_and_deserialize_clean_json() {
    for preset in [
        PresetKind::FeedbackFluid,
        PresetKind::Raymarch3D,
        PresetKind::CustomWgslRhai,
    ] {
        let proj = build_preset(preset);
        let json = serde_json::to_string_pretty(&proj).expect("serialize preset");
        let parsed: ProjectFile = serde_json::from_str(&json).expect("deserialize preset");
        assert_eq!(parsed.next_node_id, proj.next_node_id);
        assert_eq!(parsed.snarl.node_ids().count(), proj.snarl.node_ids().count());
    }
}

#[test]
fn chop_and_rhai_evaluation_work_without_panics() {
    let mut chop_rt = ChopRuntime::new();
    let lfo = evaluate_chop_node(
        &mut chop_rt,
        1,
        &NodeKind::Lfo {
            waveform: LfoWaveform::Sine,
            frequency: 1.0,
            amplitude: 2.0,
            offset: 1.0,
            phase: 0.0,
        },
        false,
        0.25,
        0.016,
        None,
        &HashMap::new(),
    );
    assert!((lfo.first_value() - 3.0).abs() < 1e-4);

    let doubled = evaluate_chop_node(
        &mut chop_rt,
        2,
        &NodeKind::Math {
            op: MathOp::Multiply,
            value: 2.0,
            in_min: 0.0,
            in_max: 1.0,
            out_min: 0.0,
            out_max: 1.0,
        },
        false,
        0.25,
        0.016,
        Some(&lfo),
        &HashMap::new(),
    );
    assert!((doubled.first_value() - 6.0).abs() < 1e-4);

    let mut dat_rt = DatRuntime::new();
    let dat = evaluate_dat_node(
        &mut dat_rt,
        3,
        &NodeKind::RhaiScript {
            script: "in_val * 0.5".into(),
        },
        0.25,
        None,
        Some(&doubled),
    );
    assert!((dat.chop_out.first_value() - 3.0).abs() < 1e-4);

    // Invalid Rhai script should record an error and not panic
    let _ = evaluate_dat_node(
        &mut dat_rt,
        4,
        &NodeKind::RhaiScript {
            script: "let x = ;;;".into(),
        },
        0.25,
        None,
        None,
    );
    assert!(dat_rt.errors.contains_key(&4));
}
