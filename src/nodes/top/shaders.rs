pub const SHADER_PASSTHROUGH: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    return textureSample(tex0, samp, uv);
}
"#;

pub const SHADER_NOISE: &str = r#"
fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u2.x), mix(c, d, u2.x), u2.y);
}

fn fbm(p_in: vec2<f32>, octaves: i32) -> f32 {
    var p = p_in;
    var val = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 8; i = i + 1) {
        if (i >= octaves) { break; }
        val = val + amp * value_noise(p);
        p = p * 2.03 + vec2<f32>(17.1, 31.7);
        amp = amp * 0.5;
    }
    return val;
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let scale = max(u.p0.x, 0.01);
    let speed = u.p0.y;
    let octaves = i32(clamp(u.p0.z, 1.0, 8.0));
    let seed = u.p0.w;
    let mono = u.p1.x > 0.5;

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5) * scale + vec2<f32>(u.time * speed, seed * 13.37);
    let r = fbm(p, octaves);
    if (mono) {
        return vec4<f32>(r, r, r, 1.0);
    }
    let g = fbm(p + vec2<f32>(5.2, 1.3), octaves);
    let b = fbm(p + vec2<f32>(1.7, 9.2), octaves);
    return vec4<f32>(r, g, b, 1.0);
}
"#;

pub const SHADER_RAMP: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let angle = radians(u.p0.x);
    let phase = u.p0.y;
    let dir = vec2<f32>(cos(angle), sin(angle));
    let t = fract(dot(uv - 0.5, dir) + 0.5 + phase);
    return mix(u.p1, u.p2, t);
}
"#;

pub const SHADER_TRANSFORM: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let tx = u.p0.x;
    let ty = u.p0.y;
    let angle = radians(u.p0.z);
    let sx = select(u.p0.w, 0.0001, abs(u.p0.w) < 0.0001);
    let sy = select(u.p1.x, 0.0001, abs(u.p1.x) < 0.0001);

    let centered = uv - vec2<f32>(0.5, 0.5) - vec2<f32>(tx, ty);
    let c = cos(-angle);
    let s = sin(-angle);
    let rot = vec2<f32>(centered.x * c - centered.y * s, centered.x * s + centered.y * c);
    let scaled = vec2<f32>(rot.x / sx, rot.y / sy) + vec2<f32>(0.5, 0.5);
    return textureSample(tex0, samp, scaled);
}
"#;

pub const SHADER_COMPOSITE: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let a = textureSample(tex0, samp, uv);
    let b = textureSample(tex1, samp, uv);
    let mode = i32(u.p0.x + 0.5);
    let opacity = clamp(u.p0.y, 0.0, 1.0);

    var res = a.rgb;
    if (mode == 0) {
        // Over (b over a)
        res = mix(a.rgb, b.rgb, b.a * opacity);
    } else if (mode == 1) {
        // Add
        res = a.rgb + b.rgb * opacity;
    } else if (mode == 2) {
        // Multiply
        res = mix(a.rgb, a.rgb * b.rgb, opacity);
    } else if (mode == 3) {
        // Screen
        let scr = 1.0 - (1.0 - a.rgb) * (1.0 - b.rgb);
        res = mix(a.rgb, scr, opacity);
    } else if (mode == 4) {
        // Difference
        res = mix(a.rgb, abs(a.rgb - b.rgb), opacity);
    } else {
        // Subtract
        res = max(a.rgb - b.rgb * opacity, vec3<f32>(0.0));
    }
    return vec4<f32>(res, max(a.a, b.a * opacity));
}
"#;

pub const SHADER_DISPLACE: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let disp = textureSample(tex1, samp, uv);
    let strength = u.p0.xy;
    let mid = u.p0.z;
    let offset = (disp.rg - vec2<f32>(mid, mid)) * strength;
    return textureSample(tex0, samp, uv + offset);
}
"#;

pub const SHADER_LEVEL: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let c = textureSample(tex0, samp, uv);
    let brightness = u.p0.x;
    let contrast = u.p0.y;
    let gamma = max(u.p0.z, 0.01);
    let saturation = u.p0.w;

    var rgb = max(c.rgb, vec3<f32>(0.0));
    rgb = pow(rgb, vec3<f32>(1.0 / gamma));
    rgb = (rgb - 0.5) * contrast + 0.5 + brightness;
    let luma = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    rgb = mix(vec3<f32>(luma), rgb, saturation);
    return vec4<f32>(max(rgb, vec3<f32>(0.0)), c.a);
}
"#;

pub const SHADER_BLUR: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let radius = u.p0.x;
    let texel = vec2<f32>(1.0, 1.0) / max(u.resolution, vec2<f32>(1.0));
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var x = -2; x <= 2; x = x + 1) {
        for (var y = -2; y <= 2; y = y + 1) {
            let w = exp(-f32(x * x + y * y) * 0.25);
            let off = vec2<f32>(f32(x), f32(y)) * texel * radius;
            sum = sum + textureSample(tex0, samp, uv + off) * w;
            total = total + w;
        }
    }
    return sum / max(total, 0.0001);
}
"#;

pub const SHADER_EDGE: &str = r#"
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let strength = u.p0.x;
    let thresh = u.p0.y;
    let t = vec2<f32>(1.0, 1.0) / max(u.resolution, vec2<f32>(1.0));

    let tl = luma(textureSample(tex0, samp, uv + vec2<f32>(-t.x, -t.y)).rgb);
    let tc = luma(textureSample(tex0, samp, uv + vec2<f32>(0.0, -t.y)).rgb);
    let tr = luma(textureSample(tex0, samp, uv + vec2<f32>(t.x, -t.y)).rgb);
    let ml = luma(textureSample(tex0, samp, uv + vec2<f32>(-t.x, 0.0)).rgb);
    let mr = luma(textureSample(tex0, samp, uv + vec2<f32>(t.x, 0.0)).rgb);
    let bl = luma(textureSample(tex0, samp, uv + vec2<f32>(-t.x, t.y)).rgb);
    let bc = luma(textureSample(tex0, samp, uv + vec2<f32>(0.0, t.y)).rgb);
    let br = luma(textureSample(tex0, samp, uv + vec2<f32>(t.x, t.y)).rgb);

    let gx = -tl - 2.0 * ml - bl + tr + 2.0 * mr + br;
    let gy = -tl - 2.0 * tc - tr + bl + 2.0 * bc + br;
    let mag = max(sqrt(gx * gx + gy * gy) * strength - thresh, 0.0);
    return vec4<f32>(mag, mag, mag, 1.0);
}
"#;

pub const SHADER_FEEDBACK: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let curr = textureSample(tex0, samp, uv);
    let prev = textureSample(tex1, samp, uv);
    let decay = clamp(u.p0.x, 0.0, 0.999);
    let reset = u.p0.y > 0.5;
    if (reset) {
        return curr;
    }
    let out_rgb = max(curr.rgb, prev.rgb * decay);
    return vec4<f32>(out_rgb, max(curr.a, prev.a * decay));
}
"#;

pub const SHADER_CONSTANT: &str = r#"
@fragment
fn fs_main(@location(0) _uv: vec2<f32>) -> @location(0) vec4<f32> {
    return u.p0;
}
"#;

pub const SHADER_CIRCLE: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((uv.x - u.p0.x) * aspect, uv.y - u.p0.y);
    let d = length(p) - u.p0.z;
    let soft = max(u.p0.w, 0.001);
    let mask = 1.0 - smoothstep(-soft, soft, d);
    return mix(u.p2, u.p1, mask);
}
"#;

pub const SHADER_HSV: &str = r#"
fn rgb2hsv(c: vec3<f32>) -> vec3<f32> {
    let K = vec4<f32>(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
    let p = mix(vec4<f32>(c.bg, K.wz), vec4<f32>(c.gb, K.xy), step(c.b, c.g));
    let q = mix(vec4<f32>(p.xyw, c.r), vec4<f32>(c.r, p.yzx), step(p.x, c.r));
    let d = q.x - min(q.w, q.y);
    let e = 1.0e-10;
    return vec3<f32>(abs(q.z + (q.w - q.y) / (6.0 * d + e)), d / (q.x + e), q.x);
}

fn hsv2rgb(c: vec3<f32>) -> vec3<f32> {
    let K = vec4<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
    let p = abs(fract(c.xxx + K.xyz) * 6.0 - K.www);
    return c.z * mix(K.xxx, clamp(p - K.xxx, vec3<f32>(0.0), vec3<f32>(1.0)), c.y);
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let c = textureSample(tex0, samp, uv);
    var hsv = rgb2hsv(max(c.rgb, vec3<f32>(0.0)));
    hsv.x = fract(hsv.x + u.p0.x);
    hsv.y = clamp(hsv.y * u.p0.y, 0.0, 2.0);
    hsv.z = max(hsv.z * u.p0.z, 0.0);
    return vec4<f32>(hsv2rgb(hsv), c.a);
}
"#;

pub const SHADER_CHROMA_KEY: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let c = textureSample(tex0, samp, uv);
    let dist = distance(c.rgb, u.p0.xyz);
    let tol = u.p0.w;
    let soft = max(u.p1.x, 0.001);
    let alpha = smoothstep(tol, tol + soft, dist);
    return vec4<f32>(c.rgb * alpha, c.a * alpha);
}
"#;

pub const SHADER_LOOKUP: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let src = textureSample(tex0, samp, uv);
    let luma = clamp(dot(src.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let lut = textureSample(tex1, samp, vec2<f32>(luma, 0.5));
    return mix(src, vec4<f32>(lut.rgb, src.a), clamp(u.p0.x, 0.0, 1.0));
}
"#;

pub const SHADER_MIRROR: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let segs = max(u.p0.x, 1.0);
    let angle_off = radians(u.p0.y);
    let zoom = max(u.p0.z, 0.01);
    let p = (uv - 0.5) / zoom;
    let r = length(p);
    var a = atan2(p.y, p.x) + angle_off;
    let sector = 6.2831853 / segs;
    a = ((a % sector) + sector) % sector;
    if (a > sector * 0.5) {
        a = sector - a;
    }
    let muv = vec2<f32>(cos(a), sin(a)) * r + 0.5;
    return textureSample(tex0, samp, muv);
}
"#;
