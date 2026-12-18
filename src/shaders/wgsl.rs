//! Composable WGSL shader snippets for `wgpu` consumers (`forn`).
//!
//! All parameterized functions mirror the corresponding Rust effect structs
//! (`CrtCollapse`, `Ember`, `Shockwave`). Default-argument wrappers
//! (`kine_crt_collapse`, `kine_ember_mask`, `kine_shockwave`) are retained for
//! concise custom shaders and backwards compatibility.
//!
//! Always pass [`crate::hash::shader_seed`] (in `[0.0, 16.0)`) for `seed`
//! uniforms so GPU noise matches CPU [`crate::hash::simplex2d`] /
//! [`crate::effects::ember::Ember`] identically.

/// 2D Simplex noise normalized to `0.0..=1.0` (exact match with [`crate::hash::simplex2d_f32`]).
///
/// Entry point: `fn kine_simplex2d(p: vec2<f32>, seed: f32) -> f32`
pub const SIMPLEX2D: &str = r#"
fn kine_mod289_v3(x: vec3<f32>) -> vec3<f32> {
    return x - floor(x * (1.0 / 289.0)) * 289.0;
}

fn kine_mod289_v2(x: vec2<f32>) -> vec2<f32> {
    return x - floor(x * (1.0 / 289.0)) * 289.0;
}

fn kine_permute3(x: vec3<f32>) -> vec3<f32> {
    return kine_mod289_v3(((x * 34.0) + 1.0) * x);
}

fn kine_simplex2d(p: vec2<f32>, seed: f32) -> f32 {
    let v = p + vec2<f32>(seed * 17.31, seed * 31.17);
    let C = vec4<f32>(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
    var i = floor(v + dot(v, C.yy));
    let x0 = v - i + dot(i, C.xx);
    let i1 = select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), x0.x > x0.y);
    var x12 = x0.xyxy + C.xxzz;
    x12 = vec4<f32>(x12.xy - i1, x12.zw);
    i = kine_mod289_v2(i);
    let p3 = kine_permute3(
        kine_permute3(i.y + vec3<f32>(0.0, i1.y, 1.0)) + i.x + vec3<f32>(0.0, i1.x, 1.0)
    );
    var m = max(
        0.5 - vec3<f32>(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)),
        vec3<f32>(0.0)
    );
    m = m * m;
    m = m * m;
    let x = 2.0 * fract(p3 * C.www) - 1.0;
    let h = abs(x) - 0.5;
    let ox = floor(x + 0.5);
    let a0 = x - ox;
    m = m * (1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h));
    let g = vec3<f32>(
        a0.x * x0.x + h.x * x0.y,
        a0.y * x12.x + h.y * x12.y,
        a0.z * x12.z + h.z * x12.w
    );
    return clamp(0.5 + 0.5 * (130.0 * dot(m, g)), 0.0, 1.0);
}
"#;

/// Two-stage CRT power-off collapse.
///
/// Entry points:
/// - `fn kine_crt_collapse_params(uv: vec2<f32>, t: f32, split_t: f32, min_line_thickness: f32) -> vec4<f32>`
/// - `fn kine_crt_collapse(uv: vec2<f32>, t: f32) -> vec4<f32>` (defaults: `0.55`, `0.02`)
///
/// Returns `vec4(sample_u, sample_v, brightness, mask)`.
pub const CRT_COLLAPSE: &str = r#"
fn kine_crt_collapse_params(
    uv: vec2<f32>,
    t: f32,
    split_t: f32,
    min_line_thickness: f32,
) -> vec4<f32> {
    let tc = clamp(t, 0.0, 1.0);
    if (tc <= 0.0) {
        return vec4<f32>(uv.x, uv.y, 1.0, 1.0);
    }
    if (tc >= 1.0) {
        return vec4<f32>(0.5, 0.5, 0.0, 0.0);
    }
    let split = clamp(split_t, 0.05, 0.95);
    let min_h = clamp(min_line_thickness, 0.001, 0.5);
    var sx = 1.0;
    var sy = 1.0;
    var bright = 1.0;
    var alpha = 1.0;
    if (tc <= split) {
        let p = tc / split;
        let inv = 1.0 - p;
        let e = 1.0 - inv * inv * inv;
        sx = 1.0 + 0.06 * e;
        sy = 1.0 + (min_h - 1.0) * e;
        bright = 1.0 + e;
    } else {
        let p = (tc - split) / (1.0 - split);
        let e = p * p;
        let glow = max(sin(p * 3.14159265), 0.0);
        let cdist = clamp(length(uv - vec2<f32>(0.5, 0.5)) * 2.0, 0.0, 1.0);
        let spot = glow * (1.0 - cdist) * (1.0 - cdist);
        sx = max(1.06 * (1.0 - e), 0.0005);
        sy = max(min_h * (1.0 - 0.5 * e), 0.0005);
        bright = 2.0 * (1.0 - p) + 0.9 * spot;
        alpha = clamp(1.0 - e, 0.0, 1.0);
    }
    let su = 0.5 + (uv.x - 0.5) / sx;
    let sv = 0.5 + (uv.y - 0.5) / sy;
    let inside = step(0.0, su) * step(su, 1.0) * step(0.0, sv) * step(sv, 1.0);
    return vec4<f32>(clamp(su, 0.0, 1.0), clamp(sv, 0.0, 1.0), bright, inside * alpha);
}

fn kine_crt_collapse(uv: vec2<f32>, t: f32) -> vec4<f32> {
    return kine_crt_collapse_params(uv, t, 0.55, 0.02);
}
"#;

/// Ember burn & upward drift built on [`SIMPLEX2D`] (`kine_simplex2d` must be included).
///
/// Exact CPU↔GPU parity with [`crate::effects::ember::Ember`] when `seed` is
/// [`crate::hash::shader_seed`].
///
/// Entry points:
/// - `fn kine_ember(uv: vec2<f32>, t: f32, seed: f32, scale: f32, edge_width: f32, direction: vec2<f32>, drift: f32) -> vec4<f32>`
///   Returns `vec4(sample_u, sample_v, alpha, heat)` with pull-mode drift matching CPU upward lift.
/// - `fn kine_ember_mask(uv: vec2<f32>, t: f32, seed: f32) -> vec2<f32>`
///   Returns `vec2(alpha, heat)` using default `Ember` parameters.
pub const EMBER_DISSOLVE: &str = r#"
fn kine_ember(
    uv: vec2<f32>,
    t: f32,
    seed: f32,
    scale: f32,
    edge_width: f32,
    direction: vec2<f32>,
    drift: f32,
) -> vec4<f32> {
    let tc = clamp(t, 0.0, 1.0);
    if (tc <= 0.0) {
        return vec4<f32>(uv.x, uv.y, 1.0, 0.0);
    }
    if (tc >= 1.0) {
        return vec4<f32>(uv.x, clamp(uv.y + drift, 0.0, 1.0), 0.0, 0.0);
    }
    let p = uv * scale;
    let n0 = kine_simplex2d(p, seed);
    let n1 = kine_simplex2d(p * 2.0, seed + 13.7);
    let n2 = kine_simplex2d(p * 4.0, seed + 27.4);
    let fbm = (n0 + 0.5 * n1 + 0.25 * n2) / 1.75;
    let bias = dot(direction, uv - vec2<f32>(0.5, 0.5));
    let threshold = clamp(fbm + bias, 0.0, 1.0);
    let ew = max(edge_width, 0.001);
    let front = tc * (1.0 + ew);
    if (front <= threshold) {
        return vec4<f32>(uv.x, uv.y, 1.0, 0.0);
    }
    if (front >= threshold + ew) {
        return vec4<f32>(uv.x, clamp(uv.y + drift, 0.0, 1.0), 0.0, 0.0);
    }
    let local = clamp((front - threshold) / ew, 0.0, 1.0);
    let l2 = local * local;
    let alpha = clamp(1.0 - l2, 0.0, 1.0);
    let heat = clamp(sin(local * 3.14159265), 0.0, 1.0);
    let curl = kine_simplex2d(p * 1.3 + vec2<f32>(17.3, 31.7), seed + 41.1);
    let su = clamp(uv.x - (curl - 0.5) * drift * 0.45 * l2, 0.0, 1.0);
    let sv = clamp(uv.y + drift * l2, 0.0, 1.0);
    return vec4<f32>(su, sv, alpha, heat);
}

fn kine_ember_mask(uv: vec2<f32>, t: f32, seed: f32) -> vec2<f32> {
    return kine_ember(uv, t, seed, 4.5, 0.14, vec2<f32>(0.0, -0.35), 0.18).zw;
}
"#;

/// Expanding radial shockwave ripple.
///
/// Entry points:
/// - `fn kine_shockwave_params(uv: vec2<f32>, origin: vec2<f32>, t: f32, width: f32, amplitude: f32) -> vec3<f32>`
/// - `fn kine_shockwave(uv: vec2<f32>, origin: vec2<f32>, t: f32) -> vec3<f32>` (defaults: `0.14`, `0.04`)
///
/// Returns `vec3(du, dv, glow)`.
pub const SHOCKWAVE: &str = r#"
fn kine_shockwave_params(
    uv: vec2<f32>,
    origin: vec2<f32>,
    t: f32,
    width: f32,
    amplitude: f32,
) -> vec3<f32> {
    let tc = clamp(t, 0.0, 1.0);
    if (tc <= 0.0 || tc >= 1.0) {
        return vec3<f32>(0.0, 0.0, 0.0);
    }
    let d = uv - origin;
    let dist = length(d);
    let radius = tc * 1.45;
    let w = max(width, 0.001);
    let delta = abs(dist - radius);
    if (delta >= w) {
        return vec3<f32>(0.0, 0.0, 0.0);
    }
    let x = 1.0 - delta / w;
    let bell = x * x * (3.0 - 2.0 * x);
    let decay = (1.0 - tc) * (1.0 - tc);
    let ramp = min(tc / 0.05, 1.0);
    let env = bell * decay * ramp;
    let dir = select(vec2<f32>(0.0, 0.0), d / dist, dist > 0.00001);
    let disp = dir * (amplitude * env);
    return vec3<f32>(disp.x, disp.y, clamp(env, 0.0, 1.0));
}

fn kine_shockwave(uv: vec2<f32>, origin: vec2<f32>, t: f32) -> vec3<f32> {
    return kine_shockwave_params(uv, origin, t, 0.14, 0.04);
}
"#;

/// Cursor trail smear helper composable with `forn`'s `PostUniform`
/// (`post.prev_cursor_pos`, `post.cursor_pos`, `post.cursor_size`, `post.cursor_age`).
///
/// Entry point:
/// `fn kine_cursor_smear(frag_px: vec2<f32>, prev_pos: vec2<f32>, curr_pos: vec2<f32>, cursor_size: vec2<f32>, cursor_age: f32, duration: f32) -> f32`
pub const CURSOR_SMEAR: &str = r#"
fn kine_cursor_smear(
    frag_px: vec2<f32>,
    prev_pos: vec2<f32>,
    curr_pos: vec2<f32>,
    cursor_size: vec2<f32>,
    cursor_age: f32,
    duration: f32,
) -> f32 {
    if (duration <= 0.0 || cursor_age < 0.0 || cursor_age >= duration) {
        return 0.0;
    }
    let fade = 1.0 - (cursor_age / duration);
    let a = prev_pos + cursor_size * 0.5;
    let b = curr_pos + cursor_size * 0.5;
    let ab = b - a;
    let len_sq = dot(ab, ab);
    if (len_sq <= 4.0) {
        return 0.0;
    }
    let proj = clamp(dot(frag_px - a, ab) / len_sq, 0.0, 1.0);
    let closest = a + ab * proj;
    let dist = length(frag_px - closest);
    let radius = max(cursor_size.x, cursor_size.y) * 0.45;
    return smoothstep(radius, 0.0, dist) * fade * fade;
}
"#;

/// Blackbody-inspired ember color ramp matching `kine::color::ember_ramp`.
///
/// Entry point: `fn kine_ember_ramp(heat: f32) -> vec3<f32>`
pub const EMBER_RAMP: &str = r#"
fn kine_ember_ramp(heat: f32) -> vec3<f32> {
    let h = clamp(heat, 0.0, 1.0);
    let deep_red = vec3<f32>(0.45, 0.04, 0.01);
    let bright_orange = vec3<f32>(1.0, 0.38, 0.04);
    let warm_yellow = vec3<f32>(1.0, 0.85, 0.35);
    let hot_white = vec3<f32>(1.0, 0.98, 0.88);
    if (h < 0.4) {
        return mix(deep_red, bright_orange, h / 0.4);
    }
    if (h < 0.78) {
        return mix(bright_orange, warm_yellow, (h - 0.4) / 0.38);
    }
    return mix(warm_yellow, hot_white, (h - 0.78) / 0.22);
}
"#;
