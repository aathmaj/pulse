use pulse::engine::addons::{convert_glsl_to_wgsl, AddonRegistry, PulseAddon, PulseCyberPackAddon};
use pulse::engine::project::{build_preset, PresetKind, ProjectFile, PulseCompMacro};
use pulse::engine::shader::{validate_wgsl, COMPUTE_PREAMBLE, TOP_PREAMBLE};
use pulse::nodes::chop::{evaluate_chop_node, ChopRuntime};
use pulse::nodes::dat::{evaluate_dat_node, DatRuntime};
use pulse::nodes::mat::evaluate_mat_node;
use pulse::nodes::sop::evaluate_sop_node;
use pulse::nodes::sop::shaders::{SHADER_PBR_3D, SHADER_RAYMARCH};
use pulse::nodes::top::compute_quad_homography_inv;
use pulse::nodes::top::particles_flow::{
    SHADER_OPTICAL_FLOW, SHADER_PARTICLE_COMPUTE, SHADER_PARTICLE_RENDER,
};
use pulse::nodes::top::shaders::*;
use pulse::nodes::{LfoWaveform, MathOp, NodeKind};
use std::collections::HashMap;

#[test]
fn all_builtin_wgsl_shaders_validate_with_naga() {
    let shaders = [
        ("passthrough", SHADER_PASSTHROUGH),
        ("constant", SHADER_CONSTANT),
        ("circle", SHADER_CIRCLE),
        ("noise", SHADER_NOISE),
        ("ramp", SHADER_RAMP),
        ("transform", SHADER_TRANSFORM),
        ("composite", SHADER_COMPOSITE),
        ("displace", SHADER_DISPLACE),
        ("level", SHADER_LEVEL),
        ("hsv", SHADER_HSV),
        ("chromakey", SHADER_CHROMA_KEY),
        ("lookup", SHADER_LOOKUP),
        ("mirror", SHADER_MIRROR),
        ("blobtrack", SHADER_BLOB_TRACK),
        ("crtglitch", SHADER_CRT_GLITCH),
        ("ascii", SHADER_ASCII_HALFTONE),
        ("curlparticles", SHADER_CURL_PARTICLES),
        ("featuretrack", SHADER_FEATURE_TRACK),
        ("quadwarp", SHADER_QUAD_WARP),
        ("slitscan", SHADER_SLIT_SCAN),
        ("reactionfluid", SHADER_REACTION_FLUID),
        ("constellation", SHADER_CONSTELLATION),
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

    let compute_full = format!("{COMPUTE_PREAMBLE}\n{}", NodeKind::default_compute_wgsl());
    assert!(
        validate_wgsl(&compute_full).is_ok(),
        "Compute shader failed naga validation: {:?}",
        validate_wgsl(&compute_full)
    );

    assert!(
        validate_wgsl(SHADER_RAYMARCH).is_ok(),
        "Raymarch shader failed naga validation: {:?}",
        validate_wgsl(SHADER_RAYMARCH)
    );

    assert!(
        validate_wgsl(SHADER_PBR_3D).is_ok(),
        "PBR 3D shader failed naga validation: {:?}",
        validate_wgsl(SHADER_PBR_3D)
    );

    for (name, src) in [
        ("particle_compute", SHADER_PARTICLE_COMPUTE),
        ("particle_render", SHADER_PARTICLE_RENDER),
        ("optical_flow", SHADER_OPTICAL_FLOW),
    ] {
        assert!(
            validate_wgsl(src).is_ok(),
            "Shader {name} failed naga validation: {:?}",
            validate_wgsl(src)
        );
    }
}

#[test]
fn quad_homography_inverse_maps_corners_accurately() {
    let tl = [0.30, 0.34];
    let tr = [0.82, 0.24];
    let br = [0.74, 0.68];
    let bl = [0.34, 0.50];
    let h_inv = compute_quad_homography_inv(tl, tr, br, bl);

    for (pt, expected) in [
        (tl, [0.0f32, 0.0]),
        (tr, [1.0, 0.0]),
        (br, [1.0, 1.0]),
        (bl, [0.0, 1.0]),
    ] {
        let r = h_inv * glam::Vec3::new(pt[0], pt[1], 1.0);
        let q = [r.x / r.z, r.y / r.z];
        assert!(
            (q[0] - expected[0]).abs() < 1e-4 && (q[1] - expected[1]).abs() < 1e-4,
            "Expected {expected:?}, got {q:?}"
        );
    }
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
        PresetKind::PbrMesh3D,
        PresetKind::ComputeKaleidoscope,
        PresetKind::InstaBlobTrack,
        PresetKind::InstaCurlFlow,
        PresetKind::InstaAsciiCrt,
        PresetKind::LiveInputStudio,
        PresetKind::ViralChromaticStreaks,
        PresetKind::ViralHandConstellation,
        PresetKind::ViralQuadSlitPortal,
        PresetKind::ViralFeatureIds,
        PresetKind::ParticleOpticalFlow,
    ] {
        let proj = build_preset(preset);
        let json = serde_json::to_string_pretty(&proj).expect("serialize preset");
        let parsed: ProjectFile = serde_json::from_str(&json).expect("deserialize preset");
        assert_eq!(parsed.next_node_id, proj.next_node_id);
        assert_eq!(parsed.snarl.node_ids().count(), proj.snarl.node_ids().count());
    }
}

#[test]
fn chop_sop_mat_and_rhai_evaluation_work_without_panics() {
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
        None,
        &HashMap::new(),
    );
    assert!((doubled.first_value() - 6.0).abs() < 1e-4);

    let env = evaluate_chop_node(
        &mut chop_rt,
        10,
        &NodeKind::TriggerChop {
            threshold: 0.5,
            attack: 0.01,
            decay: 0.1,
            sustain: 0.5,
            release: 0.1,
            manual_trigger: true,
        },
        false,
        0.1,
        0.016,
        None,
        None,
        &HashMap::new(),
    );
    assert!(env.first_value() > 0.0);

    let torus = evaluate_sop_node(
        &NodeKind::TorusSop {
            major_radius: 1.0,
            minor_radius: 0.3,
            rings: 12,
            segments: 18,
        },
        0.0,
        None,
        None,
        &HashMap::new(),
    );
    assert!(!torus.mesh.vertices.is_empty());
    assert!(!torus.mesh.indices.is_empty());

    let instanced = evaluate_sop_node(
        &NodeKind::CopySop {
            count: 10,
            radius: 1.5,
            height_step: 0.1,
            twist_deg: 20.0,
        },
        0.5,
        Some(&torus),
        None,
        &HashMap::new(),
    );
    assert_eq!(instanced.instances.len(), 10);

    let audio_out = evaluate_chop_node(
        &mut chop_rt,
        11,
        &NodeKind::AudioOutChop {
            enabled: false,
            base_freq: 220.0,
            gain: 0.15,
        },
        false,
        0.1,
        0.016,
        Some(&lfo),
        None,
        &HashMap::new(),
    );
    assert_eq!(audio_out.channels.len(), 2);

    let mat = evaluate_mat_node(
        &NodeKind::PbrMat {
            base_color: [1.0, 0.5, 0.2, 1.0],
            metallic: 0.8,
            roughness: 0.2,
            emissive: [0.0; 3],
        },
        None,
        &HashMap::new(),
    );
    assert!((mat.metallic - 0.8).abs() < 1e-4);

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

#[test]
fn addons_and_glsl_converter_validate_with_naga() {
    let reg = AddonRegistry::new();
    assert!(!reg.addons.is_empty());
    let cyber = PulseCyberPackAddon.manifest();
    for op in cyber.operators {
        let full = format!("{TOP_PREAMBLE}\n{}", op.code);
        assert!(validate_wgsl(&full).is_ok(), "Addon op {} failed naga", op.op_id);
    }

    let glsl = "vec3 col = 0.5 + 0.5 * cos(iTime + uv.xyx + vec3(0.0, 2.0, 4.0));\nreturn vec4(col, 1.0);";
    let wgsl = convert_glsl_to_wgsl(glsl);
    let full = format!("{TOP_PREAMBLE}\n{wgsl}");
    assert!(validate_wgsl(&full).is_ok(), "Converted GLSL failed naga: {wgsl}");
}

#[test]
fn base_comp_exposes_ports_and_macro_remaps_ids() {
    use egui_snarl::{InPinId, OutPinId, Snarl};
    use pulse::nodes::{NodeData, PinFamily};

    let mut sub = Snarl::new();
    let in_top = sub.insert_node(
        egui::pos2(0.0, 0.0),
        NodeData::new(10, NodeKind::InTop { port_index: 0, label: "tex_in".into() }),
    );
    let in_chop = sub.insert_node(
        egui::pos2(0.0, 120.0),
        NodeData::new(11, NodeKind::InChop { port_index: 1, label: "ctrl".into() }),
    );
    let out_top = sub.insert_node(
        egui::pos2(300.0, 0.0),
        NodeData::new(12, NodeKind::OutTop { port_index: 0, label: "tex_out".into() }),
    );
    let out_chop = sub.insert_node(
        egui::pos2(300.0, 120.0),
        NodeData::new(13, NodeKind::OutChop { port_index: 1, label: "ctrl_out".into() }),
    );
    sub.connect(OutPinId { node: in_top, output: 0 }, InPinId { node: out_top, input: 0 });
    sub.connect(OutPinId { node: in_chop, output: 0 }, InPinId { node: out_chop, input: 0 });

    let mac = PulseCompMacro {
        version: "0.5.0".into(),
        label: "TestMacro".into(),
        notes: "Test".into(),
        subnetwork: sub,
    };

    let mut next_id = 100u64;
    let inst_a = mac.instantiate(&mut next_id);
    let inst_b = mac.instantiate(&mut next_id);

    assert_eq!(inst_a.input_pins().len(), 2);
    assert_eq!(inst_a.input_pins()[0].family, PinFamily::Top);
    assert_eq!(inst_a.input_pins()[1].family, PinFamily::Chop);
    assert_eq!(inst_a.output_pins().len(), 2);
    assert_eq!(inst_a.output_pins()[0].name.as_ref(), "tex_out");
    assert_eq!(inst_a.output_pins()[1].name.as_ref(), "ctrl_out");

    // Ensure instantiated macros have disjoint internal node IDs
    if let (
        NodeKind::BaseComp { subnetwork: sa, .. },
        NodeKind::BaseComp { subnetwork: sb, .. },
    ) = (&inst_a, &inst_b)
    {
        let ids_a: Vec<u64> = sa.node_ids().map(|(_, n)| n.id).collect();
        let ids_b: Vec<u64> = sb.node_ids().map(|(_, n)| n.id).collect();
        for id in &ids_a {
            assert!(!ids_b.contains(id), "Macro instance IDs collided: {id}");
        }
    } else {
        panic!("Expected BaseComp");
    }
}
