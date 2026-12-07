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
