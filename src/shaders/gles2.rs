//! Strict GLSL ES 1.00 (`GLES2`) shader snippets for `oxin` (`wlroots` GLES2).
//!
//! Zero bitwise operators, zero array constructors, and zero GLSL ES 3.00 / WGSL syntax.
//!
//! # Floating-Point Precision Requirements
//!
//! - **`mediump`-safe** (works on all GLES2 GPUs, including 16-bit fragment GPUs
//!   like PinePhone's Mali-400): [`CRT_COLLAPSE`], [`SHOCKWAVE`], [`EMBER_RAMP`].
//! - **`highp` required** (`#ifdef GL_FRAGMENT_PRECISION_HIGH precision highp float;`):
//!   [`SIMPLEX2D`] and [`EMBER_DISSOLVE`]. `kine_permute3` peaks at
//!   `34 * 289² ≈ 2.84e6`, which fits cleanly in 32-bit IEEE `highp` float (exact
//!   integers up to `1.67e7`) but overflows 16-bit `mediump` (`max 65504`). On
//!   `mediump`-only GPUs, check `AnimStyle::needs_highp_shader()` and fall back
//!   to CPU mesh evaluation or reject `ember`.
//! - Always pass [`crate::hash::shader_seed`] (in `[0.0, 16.0)`) for the `seed`
//!   uniform so `seed * 17.31` / `seed * 31.17` preserves full mantissa precision
//!   and matches CPU [`crate::hash::simplex2d`] / [`crate::effects::ember::Ember`].

/// 2D Simplex noise normalized to `0.0..=1.0` (**requires `highp float`**).
///
/// Exact match with [`crate::hash::simplex2d_f32`].
/// Entry point: `float kine_simplex2d(vec2 p, float seed)`
pub const SIMPLEX2D: &str = r#"
vec3 kine_mod289_v3(vec3 x) {
    return x - floor(x * (1.0 / 289.0)) * 289.0;
}

vec2 kine_mod289_v2(vec2 x) {
    return x - floor(x * (1.0 / 289.0)) * 289.0;
}

vec3 kine_permute3(vec3 x) {
    return kine_mod289_v3(((x * 34.0) + 1.0) * x);
}

float kine_simplex2d(vec2 p, float seed) {
    vec2 v = p + vec2(seed * 17.31, seed * 31.17);
    const vec4 C = vec4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
    vec2 i = floor(v + dot(v, C.yy));
    vec2 x0 = v - i + dot(i, C.xx);
    vec2 i1 = (x0.x > x0.y) ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
    vec4 x12 = x0.xyxy + C.xxzz;
    x12.xy -= i1;
    i = kine_mod289_v2(i);
    vec3 p3 = kine_permute3(
        kine_permute3(i.y + vec3(0.0, i1.y, 1.0)) + i.x + vec3(0.0, i1.x, 1.0)
    );
    vec3 m = max(
        0.5 - vec3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)),
        vec3(0.0)
    );
    m = m * m;
    m = m * m;
    vec3 x = 2.0 * fract(p3 * C.www) - 1.0;
    vec3 h = abs(x) - 0.5;
    vec3 ox = floor(x + 0.5);
    vec3 a0 = x - ox;
    m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
    vec3 g;
    g.x = a0.x * x0.x + h.x * x0.y;
    g.yz = a0.yz * x12.xz + h.yz * x12.yw;
    return clamp(0.5 + 0.5 * (130.0 * dot(m, g)), 0.0, 1.0);
}
"#;

/// Two-stage CRT power-off collapse (`mediump`-safe).
///
/// Entry points:
/// - `vec4 kine_crt_collapse_params(vec2 uv, float t, float split_t, float min_line_thickness)`
/// - `vec4 kine_crt_collapse(vec2 uv, float t)` (defaults: `0.55`, `0.02`)
///
/// Returns `vec4(sample_u, sample_v, brightness, mask)`.
pub const CRT_COLLAPSE: &str = r#"
vec4 kine_crt_collapse_params(vec2 uv, float t, float split_t, float min_line_thickness) {
    float tc = clamp(t, 0.0, 1.0);
    if (tc <= 0.0) {
        return vec4(uv.x, uv.y, 1.0, 1.0);
    }
    if (tc >= 1.0) {
        return vec4(0.5, 0.5, 0.0, 0.0);
    }
    float split = clamp(split_t, 0.05, 0.95);
    float min_h = clamp(min_line_thickness, 0.001, 0.5);
    float sx = 1.0;
    float sy = 1.0;
    float bright = 1.0;
    float alpha = 1.0;
    if (tc <= split) {
        float p = tc / split;
        float inv = 1.0 - p;
        float e = 1.0 - inv * inv * inv;
        sx = 1.0 + 0.06 * e;
        sy = 1.0 + (min_h - 1.0) * e;
        bright = 1.0 + e;
    } else {
        float p = (tc - split) / (1.0 - split);
        float e = p * p;
        float glow = max(sin(p * 3.14159265), 0.0);
        float cdist = clamp(length(uv - vec2(0.5, 0.5)) * 2.0, 0.0, 1.0);
        float spot = glow * (1.0 - cdist) * (1.0 - cdist);
        sx = max(1.06 * (1.0 - e), 0.0005);
        sy = max(min_h * (1.0 - 0.5 * e), 0.0005);
        bright = 2.0 * (1.0 - p) + 0.9 * spot;
        alpha = clamp(1.0 - e, 0.0, 1.0);
    }
    float su = 0.5 + (uv.x - 0.5) / sx;
    float sv = 0.5 + (uv.y - 0.5) / sy;
    float inside = step(0.0, su) * step(su, 1.0) * step(0.0, sv) * step(sv, 1.0);
    return vec4(clamp(su, 0.0, 1.0), clamp(sv, 0.0, 1.0), bright, inside * alpha);
}

vec4 kine_crt_collapse(vec2 uv, float t) {
    return kine_crt_collapse_params(uv, t, 0.55, 0.02);
}
"#;

/// Ember burn & upward drift built on [`SIMPLEX2D`] (**requires `highp float`**;
/// `kine_simplex2d` must be included in the shader).
///
/// Exact CPU↔GPU parity with [`crate::effects::ember::Ember`] when `seed` is
/// [`crate::hash::shader_seed`].
///
/// Entry points:
/// - `vec4 kine_ember(vec2 uv, float t, float seed, float scale, float edge_width, vec2 direction, float drift)`
///   Returns `vec4(sample_u, sample_v, alpha, heat)` with pull-mode drift matching CPU upward lift.
/// - `vec2 kine_ember_mask(vec2 uv, float t, float seed)`
///   Returns `vec2(alpha, heat)` using default `Ember` parameters.
pub const EMBER_DISSOLVE: &str = r#"
vec4 kine_ember(
    vec2 uv,
    float t,
    float seed,
    float scale,
    float edge_width,
    vec2 direction,
    float drift
) {
    float tc = clamp(t, 0.0, 1.0);
    if (tc <= 0.0) {
        return vec4(uv.x, uv.y, 1.0, 0.0);
    }
    if (tc >= 1.0) {
        return vec4(uv.x, clamp(uv.y + drift, 0.0, 1.0), 0.0, 0.0);
    }
    vec2 p = uv * scale;
    float n0 = kine_simplex2d(p, seed);
    float n1 = kine_simplex2d(p * 2.0, seed + 13.7);
    float n2 = kine_simplex2d(p * 4.0, seed + 27.4);
    float fbm = (n0 + 0.5 * n1 + 0.25 * n2) / 1.75;
    float bias = dot(direction, uv - vec2(0.5, 0.5));
    float threshold = clamp(fbm + bias, 0.0, 1.0);
    float ew = max(edge_width, 0.001);
    float front = tc * (1.0 + ew);
    if (front <= threshold) {
        return vec4(uv.x, uv.y, 1.0, 0.0);
    }
    if (front >= threshold + ew) {
        return vec4(uv.x, clamp(uv.y + drift, 0.0, 1.0), 0.0, 0.0);
    }
    float local = clamp((front - threshold) / ew, 0.0, 1.0);
    float l2 = local * local;
    float alpha = clamp(1.0 - l2, 0.0, 1.0);
    float heat = clamp(sin(local * 3.14159265), 0.0, 1.0);
    float curl = kine_simplex2d(p * 1.3 + vec2(17.3, 31.7), seed + 41.1);
    float su = clamp(uv.x - (curl - 0.5) * drift * 0.45 * l2, 0.0, 1.0);
    float sv = clamp(uv.y + drift * l2, 0.0, 1.0);
    return vec4(su, sv, alpha, heat);
}

vec2 kine_ember_mask(vec2 uv, float t, float seed) {
    return kine_ember(uv, t, seed, 4.5, 0.14, vec2(0.0, -0.35), 0.18).zw;
}
"#;

/// Expanding radial shockwave ripple (`mediump`-safe).
///
/// Entry points:
/// - `vec3 kine_shockwave_params(vec2 uv, vec2 origin, float t, float width, float amplitude)`
/// - `vec3 kine_shockwave(vec2 uv, vec2 origin, float t)` (defaults: `0.14`, `0.04`)
///
/// Returns `vec3(du, dv, glow)`.
pub const SHOCKWAVE: &str = r#"
vec3 kine_shockwave_params(vec2 uv, vec2 origin, float t, float width, float amplitude) {
    float tc = clamp(t, 0.0, 1.0);
    if (tc <= 0.0 || tc >= 1.0) {
        return vec3(0.0, 0.0, 0.0);
    }
    vec2 d = uv - origin;
    float dist = length(d);
    float radius = tc * 1.45;
    float w = max(width, 0.001);
    float delta = abs(dist - radius);
    if (delta >= w) {
        return vec3(0.0, 0.0, 0.0);
    }
    float x = 1.0 - delta / w;
    float bell = x * x * (3.0 - 2.0 * x);
    float decay = (1.0 - tc) * (1.0 - tc);
    float ramp = min(tc / 0.05, 1.0);
    float env = bell * decay * ramp;
    vec2 dir = (dist > 0.00001) ? (d / dist) : vec2(0.0, 0.0);
    vec2 disp = dir * (amplitude * env);
    return vec3(disp.x, disp.y, clamp(env, 0.0, 1.0));
}

vec3 kine_shockwave(vec2 uv, vec2 origin, float t) {
    return kine_shockwave_params(uv, origin, t, 0.14, 0.04);
}
"#;

/// Blackbody-inspired ember color ramp matching `kine::color::ember_ramp` (`mediump`-safe).
///
/// Entry point: `vec3 kine_ember_ramp(float heat)`
pub const EMBER_RAMP: &str = r#"
vec3 kine_ember_ramp(float heat) {
    float h = clamp(heat, 0.0, 1.0);
    vec3 deep_red = vec3(0.45, 0.04, 0.01);
    vec3 bright_orange = vec3(1.0, 0.38, 0.04);
    vec3 warm_yellow = vec3(1.0, 0.85, 0.35);
    vec3 hot_white = vec3(1.0, 0.98, 0.88);
    if (h < 0.4) {
        return mix(deep_red, bright_orange, h / 0.4);
    }
    if (h < 0.78) {
        return mix(bright_orange, warm_yellow, (h - 0.4) / 0.38);
    }
    return mix(warm_yellow, hot_white, (h - 0.78) / 0.22);
}
"#;
