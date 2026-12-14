pub const SHADER_RAYMARCH: &str = r#"
struct SdfPrim {
    pos_shape: vec4<f32>,   // xyz = pos, w = shape (0=sphere,1=box,2=torus,3=octahedron)
    size_op: vec4<f32>,     // xyz = size, w = combine_op (0=union,1=smooth_union,2=sub,3=intersect)
    color_k: vec4<f32>,     // rgb = color, w = smooth_k
};

struct RaymarchUniforms {
    time: f32,
    prim_count: u32,
    max_steps: u32,
    ambient: f32,
    resolution: vec2<f32>,
    fov_rad: f32,
    glow: f32,
    cam_pos: vec4<f32>,
    cam_target: vec4<f32>,
    light_dir: vec4<f32>,
    light_col: vec4<f32>,
    prims: array<SdfPrim, 16>,
};

@group(0) @binding(0) var<uniform> u: RaymarchUniforms;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var out: VertexOut;
    let x = f32((idx << 1u) & 2u);
    let y = f32(idx & 2u);
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

fn sd_sphere(p: vec3<f32>, r: f32) -> f32 {
    return length(p) - r;
}

fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

fn sd_torus(p: vec3<f32>, t: vec2<f32>) -> f32 {
    let q = vec2<f32>(length(p.xz) - t.x, p.y);
    return length(q) - t.y;
}

fn sd_octahedron(p_in: vec3<f32>, s: f32) -> f32 {
    let p = abs(p_in);
    return (p.x + p.y + p.z - s) * 0.57735027;
}

fn eval_prim(p: vec3<f32>, prim: SdfPrim) -> f32 {
    let lp = p - prim.pos_shape.xyz;
    let shape = i32(prim.pos_shape.w + 0.5);
    let sz = prim.size_op.xyz;
    if (shape == 0) {
        return sd_sphere(lp, sz.x);
    } else if (shape == 1) {
        return sd_box(lp, sz);
    } else if (shape == 2) {
        return sd_torus(lp, vec2<f32>(sz.x, sz.y * 0.4));
    } else {
        return sd_octahedron(lp, sz.x);
    }
}

fn op_smooth_union(d1: f32, d2: f32, k: f32) -> vec2<f32> {
    let h = clamp(0.5 + 0.5 * (d2 - d1) / max(k, 0.001), 0.0, 1.0);
    let d = mix(d2, d1, h) - k * h * (1.0 - h);
    return vec2<f32>(d, h);
}

fn map_scene(p: vec3<f32>) -> vec4<f32> {
    if (u.prim_count == 0u) {
        return vec4<f32>(sd_sphere(p, 0.8), 0.3, 0.8, 1.0);
    }
    var d = eval_prim(p, u.prims[0]);
    var col = u.prims[0].color_k.rgb;
    for (var i = 1u; i < min(u.prim_count, 16u); i = i + 1u) {
        let prim = u.prims[i];
        let d2 = eval_prim(p, prim);
        let c2 = prim.color_k.rgb;
        let op = i32(prim.size_op.w + 0.5);
        let k = prim.color_k.w;
        if (op == 0) {
            if (d2 < d) { d = d2; col = c2; }
        } else if (op == 1) {
            let su = op_smooth_union(d, d2, k);
            d = su.x;
            col = mix(c2, col, su.y);
        } else if (op == 2) {
            if (-d2 > d) { d = -d2; col = c2; }
        } else {
            if (d2 > d) { d = d2; col = c2; }
        }
    }
    return vec4<f32>(d, col);
}

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.0015, 0.0);
    return normalize(vec3<f32>(
        map_scene(p + e.xyy).x - map_scene(p - e.xyy).x,
        map_scene(p + e.yxy).x - map_scene(p - e.yxy).x,
        map_scene(p + e.yyx).x - map_scene(p - e.yyx).x
    ));
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let ndc = vec2<f32>((uv.x - 0.5) * 2.0 * aspect, (0.5 - uv.y) * 2.0);
    let ro = u.cam_pos.xyz;
    let ta = u.cam_target.xyz;
    let ww = normalize(ta - ro);
    let uu = normalize(cross(ww, vec3<f32>(0.0, 1.0, 0.0)));
    let vv = cross(uu, ww);
    let fl = 1.0 / max(tan(u.fov_rad * 0.5), 0.01);
    let rd = normalize(ndc.x * uu + ndc.y * vv + fl * ww);

    var t = 0.0;
    var min_d = 100.0;
    var hit_col = vec3<f32>(0.0);
    var hit = false;

    for (var i = 0u; i < min(u.max_steps, 128u); i = i + 1u) {
        let p = ro + rd * t;
        let res = map_scene(p);
        min_d = min(min_d, res.x);
        if (res.x < 0.0015) {
            hit = true;
            hit_col = res.yzw;
            break;
        }
        if (t > 40.0) { break; }
        t = t + res.x;
    }

    var col = vec3<f32>(0.02, 0.025, 0.04);
    if (hit) {
        let p = ro + rd * t;
        let n = calc_normal(p);
        let l = normalize(u.light_dir.xyz);
        let diff = max(dot(n, l), 0.0);
        let half_v = normalize(l - rd);
        let spec = pow(max(dot(n, half_v), 0.0), 32.0);
        col = hit_col * (u.ambient + diff * u.light_col.rgb * u.light_col.w) + spec * 0.35 * u.light_col.rgb;
    } else {
        col = col + vec3<f32>(0.15, 0.45, 0.85) * exp(-min_d * 4.0) * u.glow;
    }
    return vec4<f32>(col, 1.0);
}
"#;

pub const SHADER_PBR_3D: &str = r#"
struct Render3DUniforms {
    mvp: mat4x4<f32>,
    model: mat4x4<f32>,
    cam_pos: vec4<f32>,
    light_dir: vec4<f32>,
    light_col: vec4<f32>,
    base_color: vec4<f32>,
    pbr_params: vec4<f32>, // x=metallic, y=roughness, z=ambient, w=exposure
    emissive: vec4<f32>,   // rgb=emissive, w=use_color_map (>0.5)
    instance_offsets: array<vec4<f32>, 64>, // xyz=offset, w=rot_y_rad
};

@group(0) @binding(0) var<uniform> u: Render3DUniforms;
@group(0) @binding(1) var color_map: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(instance_index) inst_id: u32, in: VIn) -> VOut {
    var out: VOut;
    let inst = u.instance_offsets[min(inst_id, 63u)];
    let c = cos(inst.w);
    let s = sin(inst.w);
    let rpos = vec3<f32>(in.pos.x * c - in.pos.z * s, in.pos.y, in.pos.x * s + in.pos.z * c) + inst.xyz;
    let rnorm = vec3<f32>(in.normal.x * c - in.normal.z * s, in.normal.y, in.normal.x * s + in.normal.z * c);

    let wp = (u.model * vec4<f32>(rpos, 1.0)).xyz;
    out.clip_pos = u.mvp * vec4<f32>(rpos, 1.0);
    out.world_pos = wp;
    out.normal = normalize((u.model * vec4<f32>(rnorm, 0.0)).xyz);
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(u.cam_pos.xyz - in.world_pos);
    let l = normalize(u.light_dir.xyz);
    let h = normalize(v + l);

    let tex_col = textureSample(color_map, samp, in.uv).rgb;
    let albedo = mix(u.base_color.rgb, u.base_color.rgb * tex_col, step(0.5, u.emissive.w));
    let metallic = clamp(u.pbr_params.x, 0.0, 1.0);
    let roughness = clamp(u.pbr_params.y, 0.05, 1.0);
    let ambient = u.pbr_params.z;
    let exposure = max(u.pbr_params.w, 0.1);

    let ndotl = max(dot(n, l), 0.0);
    let ndoth = max(dot(n, h), 0.0);
    let ndotv = max(dot(n, v), 0.001);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
    let shininess = mix(128.0, 4.0, roughness * roughness);
    let spec = fresnel * pow(ndoth, shininess) * (1.0 / (roughness + 0.25));

    let diff = albedo * (1.0 - metallic) * ndotl;
    let rim = pow(1.0 - ndotv, 3.0) * 0.18 * vec3<f32>(0.3, 0.6, 1.0);
    let lit = (ambient * albedo + (diff + spec) * u.light_col.rgb * u.light_col.w + u.emissive.rgb + rim) * exposure;
    return vec4<f32>(lit, u.base_color.a);
}
"#;
