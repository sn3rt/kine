//! Renderer-agnostic color math: 8-bit and float RGB/RGBA conversions,
//! interpolation, premultiplication, distance, hex/X11 parsing, and color ramps.

/// 24-bit sRGB color `[r, g, b]` in `0..=255`.
pub type Rgb8 = [u8; 3];

/// Normalized RGB color `[r, g, b]` in `0.0..=1.0`.
pub type RgbF32 = [f32; 3];

/// Normalized RGBA color `[r, g, b, a]` in `0.0..=1.0`.
pub type RgbaF32 = [f32; 4];

/// Convert 8-bit RGB to normalized `[0.0, 1.0]` float RGB.
#[inline]
pub fn rgb8_to_f32(c: Rgb8) -> RgbF32 {
    [
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    ]
}

/// Convert normalized `[0.0, 1.0]` float RGB to 8-bit RGB (clamped and rounded).
#[inline]
pub fn rgbf32_to_u8(c: RgbF32) -> Rgb8 {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [ch(c[0]), ch(c[1]), ch(c[2])]
}

/// Parse `#RGB` or `#RRGGBB` hex color strings (leading/trailing whitespace ignored).
pub fn parse_hex(spec: &str) -> Option<Rgb8> {
    let hex = spec.trim().strip_prefix('#')?;
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            Some([r * 17, g * 17, b * 17])
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some([r, g, b])
        }
        _ => None,
    }
}

/// Parse an X11 `rgb:R/G/B` (1–4 hex digits per channel) or `#RGB`/`#RRGGBB` color spec.
pub fn parse_x11(spec: &str) -> Option<Rgb8> {
    let s = spec.trim();
    if let Some(rest) = s.strip_prefix("rgb:") {
        let mut out = [0u8; 3];
        let mut parts = rest.split('/');
        for slot in &mut out {
            let p = parts.next()?;
            if p.is_empty() || p.len() > 4 {
                return None;
            }
            let v = u32::from_str_radix(p, 16).ok()?;
            let max = (1u32 << (4 * p.len())) - 1;
            *slot = ((v * 255 + max / 2) / max) as u8;
        }
        return parts.next().is_none().then_some(out);
    }
    parse_hex(s)
}

/// Linearly interpolate 8-bit RGB `a` toward `b` by `t` clamped to `0.0..=1.0`.
#[inline]
pub fn lerp_u8(a: Rgb8, b: Rgb8, t: f32) -> Rgb8 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// Linearly interpolate float RGB `a` toward `b` by `t` clamped to `0.0..=1.0`.
#[inline]
pub fn lerp_f32(a: RgbF32, b: RgbF32, t: f32) -> RgbF32 {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Premultiply clamped `rgb` by clamped `alpha`.
#[inline]
pub fn premultiply(rgb: RgbF32, alpha: f32) -> RgbaF32 {
    let a = alpha.clamp(0.0, 1.0);
    [
        rgb[0].clamp(0.0, 1.0) * a,
        rgb[1].clamp(0.0, 1.0) * a,
        rgb[2].clamp(0.0, 1.0) * a,
        a,
    ]
}

/// Squared Euclidean distance between two 8-bit RGB colors.
///
/// Matches the `<= 18` visibility threshold used by `buff` and `krax`.
#[inline]
pub const fn dist_sq_u8(a: Rgb8, b: Rgb8) -> u32 {
    let dr = a[0] as i32 - b[0] as i32;
    let dg = a[1] as i32 - b[1] as i32;
    let db = a[2] as i32 - b[2] as i32;
    (dr * dr + dg * dg + db * db) as u32
}

/// Smooth blackbody-inspired color ramp for ember/burn effects (`heat` in `0.0..=1.0`):
/// deep char red -> glowing orange -> bright yellow-white.
pub fn ember_ramp(heat: f32) -> RgbF32 {
    let h = heat.clamp(0.0, 1.0);
    const DEEP_RED: RgbF32 = [0.45, 0.04, 0.01];
    const BRIGHT_ORANGE: RgbF32 = [1.0, 0.38, 0.04];
    const WARM_YELLOW: RgbF32 = [1.0, 0.85, 0.35];
    const HOT_WHITE: RgbF32 = [1.0, 0.98, 0.88];

    if h < 0.4 {
        lerp_f32(DEEP_RED, BRIGHT_ORANGE, h / 0.4)
    } else if h < 0.78 {
        lerp_f32(BRIGHT_ORANGE, WARM_YELLOW, (h - 0.4) / 0.38)
    } else {
        lerp_f32(WARM_YELLOW, HOT_WHITE, (h - 0.78) / 0.22)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_x11_parsing() {
        assert_eq!(parse_hex("#1e1e2e"), Some([0x1e, 0x1e, 0x2e]));
        assert_eq!(parse_hex("#0f8"), Some([0x00, 0xff, 0x88]));
        assert_eq!(parse_hex("  #AABBCC "), Some([0xaa, 0xbb, 0xcc]));
        assert_eq!(parse_hex("1e1e2e"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#zzzzzz"), None);

        assert_eq!(parse_x11("rgb:ffff/0000/8080"), Some([255, 0, 128]));
        assert_eq!(parse_x11("rgb:ff/00/80"), Some([255, 0, 128]));
        assert_eq!(parse_x11("rgb:f/0/8"), Some([255, 0, 136]));
        assert_eq!(parse_x11("#1e1e2e"), Some([0x1e, 0x1e, 0x2e]));
        assert_eq!(parse_x11("rgb:ff/00"), None);
    }

    #[test]
    fn conversions_lerp_and_distance() {
        let f = rgb8_to_f32([255, 128, 0]);
        assert_eq!(rgbf32_to_u8(f), [255, 128, 0]);

        assert_eq!(lerp_u8([0, 0, 0], [200, 100, 50], 0.5), [100, 50, 25]);
        assert_eq!(lerp_u8([10, 10, 10], [0, 0, 0], 2.0), [0, 0, 0]);
        assert_eq!(
            lerp_f32([0.0, 0.5, 1.0], [1.0, 0.5, 0.0], 0.5),
            [0.5, 0.5, 0.5]
        );

        assert_eq!(premultiply([1.0, 0.5, 0.0], 0.5), [0.5, 0.25, 0.0, 0.5]);
        assert_eq!(dist_sq_u8([0, 0, 0], [3, 4, 0]), 25);
    }

    #[test]
    fn ember_ramp_brightens_monotonically() {
        let cold = ember_ramp(0.0);
        let mid = ember_ramp(0.5);
        let hot = ember_ramp(1.0);
        let lum = |c: RgbF32| c[0] + c[1] + c[2];
        assert!(lum(cold) < lum(mid));
        assert!(lum(mid) < lum(hot));
        assert!(hot[0] >= 0.99 && hot[1] >= 0.95 && hot[2] >= 0.85);
    }
}
