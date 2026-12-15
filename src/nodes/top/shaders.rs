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

pub const SHADER_BLOB_TRACK: &str = r#"
fn cell_luma(uv: vec2<f32>) -> f32 {
    let c = textureSample(tex0, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let base = textureSample(tex0, samp, uv);
    let thresh = clamp(u.p0.x, 0.05, 0.95);
    let box_scale = clamp(u.p0.y, 0.2, 1.5);
    let bg_mix = clamp(u.p0.z, 0.0, 1.0);
    let grid = vec2<f32>(8.0, 5.0);

    var overlay = vec3<f32>(0.0);
    let cell_uv = uv * grid;
    let cid = floor(cell_uv);
    let local = fract(cell_uv) - 0.5;

    // Check 3x3 neighborhood of cells for active blobs and draw crisp corner-bracket boxes
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let ncid = cid + vec2<f32>(f32(dx), f32(dy));
            if (ncid.x < 0.0 || ncid.y < 0.0 || ncid.x >= grid.x || ncid.y >= grid.y) { continue; }
            let center = (ncid + 0.5) / grid;
            let lum = cell_luma(center);
            if (lum > thresh) {
                let p = (uv - center) * grid;
                let half_sz = (0.34 + 0.14 * lum) * box_scale;
                let d = abs(p) - vec2<f32>(half_sz);
                let border = abs(max(d.x, d.y));
                let corner = step(half_sz * 0.45, max(abs(p.x), abs(p.y)));
                let box_mask = (1.0 - smoothstep(0.015, 0.04, border)) * corner;

                // Crosshair at center
                let cross_h = (1.0 - smoothstep(0.01, 0.025, abs(p.y))) * step(abs(p.x), 0.12);
                let cross_v = (1.0 - smoothstep(0.01, 0.025, abs(p.x))) * step(abs(p.y), 0.12);

                let neon = mix(vec3<f32>(0.1, 0.95, 0.85), vec3<f32>(0.98, 0.25, 0.75), fract(ncid.x * 0.37 + ncid.y * 0.23));
                overlay = max(overlay, neon * max(box_mask, max(cross_h, cross_v)));
            }
        }
    }

    // Subtle HUD grid lines
    let grid_line = max(
        1.0 - smoothstep(0.0, 0.02, abs(local.x + 0.5) - 0.49),
        1.0 - smoothstep(0.0, 0.02, abs(local.y + 0.5) - 0.49)
    );
    let col = base.rgb * bg_mix + overlay + vec3<f32>(0.08, 0.18, 0.28) * grid_line * 0.25;
    return vec4<f32>(col, 1.0);
}
"#;

pub const SHADER_CRT_GLITCH: &str = r#"
fn hash11(p: f32) -> f32 {
    return fract(sin(p * 127.1) * 43758.5453123);
}

@fragment
fn fs_main(@location(0) uv_in: vec2<f32>) -> @location(0) vec4<f32> {
    let rgb_split = u.p0.x;
    let glitch = u.p0.y;
    let scanlines = u.p0.z;
    let curve = u.p0.w;

    // Subtle CRT barrel distortion
    let centered = uv_in * 2.0 - 1.0;
    let offset = centered.yx * centered.yx * curve;
    var uv = (centered + centered * offset) * 0.5 + 0.5;

    // Horizontal glitch tear bands
    let band = floor(uv.y * 24.0 + floor(u.time * 12.0));
    let n = hash11(band);
    if (n > 1.0 - glitch * 0.35) {
        uv.x = fract(uv.x + (hash11(band + 7.3) - 0.5) * glitch * 0.25);
    }

    let r = textureSample(tex0, samp, uv + vec2<f32>(rgb_split, 0.0)).r;
    let g = textureSample(tex0, samp, uv).g;
    let b = textureSample(tex0, samp, uv - vec2<f32>(rgb_split, 0.0)).b;
    var col = vec3<f32>(r, g, b);

    // Scanlines
    let scan = 1.0 - scanlines * (0.5 + 0.5 * sin(uv.y * u.resolution.y * 1.5));
    col = col * scan;

    // Vignette
    let vig = clamp(1.0 - dot(centered, centered) * 0.22, 0.0, 1.0);
    return vec4<f32>(col * vig, 1.0);
}
"#;

pub const SHADER_ASCII_HALFTONE: &str = r#"
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let density = clamp(u.p0.x, 12.0, 140.0);
    let contrast = clamp(u.p0.y, 0.2, 3.0);
    let mono = u.p0.z > 0.5;

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let cells = vec2<f32>(density * aspect, density);
    let cell_uv = (floor(uv * cells) + 0.5) / cells;
    let local = fract(uv * cells) - 0.5;

    let src = textureSample(tex0, samp, cell_uv).rgb;
    let luma = clamp(dot(src, vec3<f32>(0.2126, 0.7152, 0.0722)) * contrast, 0.0, 1.0);

    // Quantized digital glyph / halftone ring + dot
    let d = length(local);
    let dot_mask = 1.0 - smoothstep(luma * 0.45 - 0.05, luma * 0.45 + 0.05, d);
    let ring_mask = (1.0 - smoothstep(0.02, 0.06, abs(d - 0.34))) * step(0.55, luma);
    let glyph = max(dot_mask, ring_mask * 0.8);

    let tint = select(src, vec3<f32>(0.2, 0.95, 0.65), mono);
    return vec4<f32>(tint * glyph, 1.0);
}
"#;

pub const SHADER_CURL_PARTICLES: &str = r#"
fn hash22(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let speed = u.p0.x;
    let turb = u.p0.y;
    let p_size = clamp(u.p0.z, 0.002, 0.08);
    let energy = u.p0.w;

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
    let t = u.time * speed;

    var col = vec3<f32>(0.01, 0.015, 0.03);
    let count = 36;
    for (var i = 0; i < count; i = i + 1) {
        let fi = f32(i);
        let seed = hash22(vec2<f32>(fi * 1.37, fi * 2.91));
        let angle = seed.x * 6.28318 + sin(t * 0.7 + seed.y * 6.28) * turb;
        let rad = 0.12 + 0.34 * fract(seed.y + t * 0.12 + 0.08 * sin(fi + t));
        let pos = vec2<f32>(cos(angle), sin(angle)) * rad + vec2<f32>(
            sin(t * 1.3 + fi) * 0.08 * turb,
            cos(t * 1.1 + fi * 1.7) * 0.08 * turb
        );
        let d = length(p - pos);
        let glow = exp(-d / max(p_size * (1.0 + energy * 0.6), 0.002));
        let hue = mix(vec3<f32>(0.15, 0.75, 1.0), vec3<f32>(1.0, 0.25, 0.65), fract(fi * 0.13 + t * 0.1));
        col = col + hue * glow * 0.45;
    }
    return vec4<f32>(col, 1.0);
}
"#;
