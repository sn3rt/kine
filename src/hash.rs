//! Deterministic hashing, seed generation, and pure-Rust 2D Simplex / fBm noise.
//!
//! Preserves the exact `lowbias32` and `splitmix64` hash formulas used by
//! `oxin`, `krax`, and `buff`, and uses the same float-only `mod289` Simplex
//! noise as `kine::shaders::{wgsl,gles2}` so CPU and GPU effects burn and
//! animate identically for the same seed.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Well-mixed 32-bit integer hash (`lowbias32`).
#[inline]
pub const fn hash32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// Deterministic float in `[0.0, 1.0)` for column/index `i` and `salt`.
#[inline]
pub fn unit32(seed: u32, i: i32, salt: u32) -> f32 {
    let h = hash32(seed ^ hash32((i as u32).wrapping_mul(4).wrapping_add(salt)));
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Well-mixed 64-bit integer hash (`splitmix64`).
#[inline]
pub const fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Deterministic float in `[0.0, 1.0)` from a 64-bit seed, coordinates `(a, b)`, and `salt`.
#[inline]
pub fn unit64(seed: u64, a: u64, b: u64, salt: u64) -> f32 {
    let h = mix64(seed ^ mix64((a << 32) ^ (b << 4) ^ salt));
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// Fold a 64-bit seed into 32 bits for 32-bit effects (e.g. Rain, Ember).
#[inline]
pub const fn fold_seed(seed: u64) -> u32 {
    (seed ^ (seed >> 32)) as u32
}

/// Fold an arbitrary `u32` seed into a small float in `[0.0, 16.0)` suitable for
/// GPU shader uniforms (`kine_simplex2d`, `kine_ember`).
///
/// Passing a raw `u32` cast to `f32` directly into `seed * 17.31` overflows
/// 24-bit mantissa precision; folding through `shader_seed` keeps coordinate
/// offsets small (`< 500.0`) and guarantees CPU↔GPU noise parity.
#[inline]
pub fn shader_seed(seed: u32) -> f32 {
    ((hash32(seed) >> 8) as f32 / (1u32 << 24) as f32) * 16.0
}

/// Generate a fresh 64-bit seed for a new animation run.
pub fn next_seed() -> u64 {
    static RUNS: AtomicU64 = AtomicU64::new(0);
    let n = RUNS.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()));
    mix64(n.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ nanos)
}

/// Generate a fresh 32-bit seed for a new animation run.
pub fn next_seed32() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    hash32(n.wrapping_mul(0x9e37_79b9) ^ nanos)
}

#[inline]
fn mod289_f(x: f32) -> f32 {
    x - (x * (1.0 / 289.0)).floor() * 289.0
}

#[inline]
fn permute_f(x: f32) -> f32 {
    mod289_f(((x * 34.0) + 1.0) * x)
}

#[inline]
fn fract_glsl(x: f32) -> f32 {
    x - x.floor()
}

/// Pure-float 2D Simplex noise (`mod289` / `permute3`) normalized into `0.0..=1.0`.
///
/// Uses the exact same math as `kine::shaders::{wgsl,gles2}::SIMPLEX2D`
/// (`kine_simplex2d(p, seed)`). Pass `shader_seed(u32_seed)` so `seed` stays in
/// `[0.0, 16.0)` with full float precision.
pub fn simplex2d_f32(px: f32, py: f32, seed: f32) -> f32 {
    if !px.is_finite() || !py.is_finite() || !seed.is_finite() {
        return 0.5;
    }

    const CX: f32 = 0.211_324_87; // (3.0 - sqrt(3.0)) / 6.0
    const CY: f32 = 0.366_025_4; // 0.5 * (sqrt(3.0) - 1.0)
    const CZ: f32 = -0.577_350_26; // -1.0 + 2.0 * CX
    const CW: f32 = 0.024_390_243; // 1.0 / 41.0

    let vx = px + seed * 17.31;
    let vy = py + seed * 31.17;

    let s = (vx + vy) * CY;
    let mut ix = (vx + s).floor();
    let mut iy = (vy + s).floor();

    let t = (ix + iy) * CX;
    let x0x = vx - ix + t;
    let x0y = vy - iy + t;

    let (i1x, i1y) = if x0x > x0y {
        (1.0f32, 0.0f32)
    } else {
        (0.0f32, 1.0f32)
    };

    let x1x = x0x + CX - i1x;
    let x1y = x0y + CX - i1y;
    let x2x = x0x + CZ;
    let x2y = x0y + CZ;

    ix = mod289_f(ix);
    iy = mod289_f(iy);

    let p0 = permute_f(permute_f(iy) + ix);
    let p1 = permute_f(permute_f(iy + i1y) + ix + i1x);
    let p2 = permute_f(permute_f(iy + 1.0) + ix + 1.0);

    let mut m0 = (0.5 - (x0x * x0x + x0y * x0y)).max(0.0);
    let mut m1 = (0.5 - (x1x * x1x + x1y * x1y)).max(0.0);
    let mut m2 = (0.5 - (x2x * x2x + x2y * x2y)).max(0.0);
    m0 *= m0;
    m0 *= m0;
    m1 *= m1;
    m1 *= m1;
    m2 *= m2;
    m2 *= m2;

    let gx0 = 2.0 * fract_glsl(p0 * CW) - 1.0;
    let gx1 = 2.0 * fract_glsl(p1 * CW) - 1.0;
    let gx2 = 2.0 * fract_glsl(p2 * CW) - 1.0;

    let h0 = gx0.abs() - 0.5;
    let h1 = gx1.abs() - 0.5;
    let h2 = gx2.abs() - 0.5;

    let a0 = gx0 - (gx0 + 0.5).floor();
    let a1 = gx1 - (gx1 + 0.5).floor();
    let a2 = gx2 - (gx2 + 0.5).floor();

    m0 *= 1.792_842_9 - 0.853_734_7 * (a0 * a0 + h0 * h0);
    m1 *= 1.792_842_9 - 0.853_734_7 * (a1 * a1 + h1 * h1);
    m2 *= 1.792_842_9 - 0.853_734_7 * (a2 * a2 + h2 * h2);

    let g0 = a0 * x0x + h0 * x0y;
    let g1 = a1 * x1x + h1 * x1y;
    let g2 = a2 * x2x + h2 * x2y;

    (0.5 + 0.5 * (130.0 * (m0 * g0 + m1 * g1 + m2 * g2))).clamp(0.0, 1.0)
}

/// Pure-Rust 2D Simplex noise normalized into `0.0..=1.0`, matching GPU
/// `kine_simplex2d(vec2(x, y), shader_seed(seed))`.
#[inline]
pub fn simplex2d(x: f32, y: f32, seed: u32) -> f32 {
    simplex2d_f32(x, y, shader_seed(seed))
}

/// Fractal Brownian motion built on [`simplex2d_f32`], stacking `1..=6` octaves
/// with lacunarity `2.0`, gain `0.5`, and `+13.7` per-octave seed step, normalized
/// to `0.0..=1.0` (exact match with WGSL/GLES2 `kine_ember`).
pub fn fbm2d_f32(x: f32, y: f32, seed: f32, octaves: u8) -> f32 {
    let count = octaves.clamp(1, 6);
    let mut freq = 1.0f32;
    let mut amp = 1.0f32;
    let mut sum = 0.0f32;
    let mut norm = 0.0f32;

    for oct in 0..count {
        let oct_seed = seed + f32::from(oct) * 13.7;
        sum += simplex2d_f32(x * freq, y * freq, oct_seed) * amp;
        norm += amp;
        freq *= 2.0;
        amp *= 0.5;
    }

    (sum / norm).clamp(0.0, 1.0)
}

/// Fractal Brownian motion built on [`simplex2d`], stacking `1..=6` octaves
/// with lacunarity `2.0` and gain `0.5`, normalized to `0.0..=1.0`.
#[inline]
pub fn fbm2d(x: f32, y: f32, seed: u32, octaves: u8) -> f32 {
    fbm2d_f32(x, y, shader_seed(seed), octaves)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_deterministic_and_well_distributed() {
        assert_eq!(hash32(0), 0);
        assert_eq!(hash32(42), hash32(42));
        assert_ne!(hash32(1), hash32(2));

        assert_eq!(mix64(0), 0);
        assert_eq!(mix64(42), mix64(42));
        assert_ne!(mix64(1), mix64(2));
        assert_eq!(fold_seed(0x0000_0001_0000_0002), 3);

        for seed in [0u32, 1, 7, 42, 0xdead_beef, u32::MAX] {
            let s = shader_seed(seed);
            assert!(
                (0.0..16.0).contains(&s) && s.is_finite(),
                "seed {seed}: {s}"
            );
        }
        assert_ne!(shader_seed(1), shader_seed(2));

        for i in -5..50 {
            let u = unit32(7, i, 0);
            assert!((0.0..1.0).contains(&u), "unit32 out of bounds: {u}");
            let u6 = unit64(7, i as u64, 3, 1);
            assert!((0.0..1.0).contains(&u6), "unit64 out of bounds: {u6}");
        }
    }

    #[test]
    fn next_seeds_vary_between_calls() {
        assert_ne!(next_seed(), next_seed());
        assert_ne!(next_seed32(), next_seed32());
    }

    #[test]
    fn simplex_and_fbm_are_bounded_non_constant_and_match_f32_overloads() {
        let mut min_s = f32::INFINITY;
        let mut max_s = f32::NEG_INFINITY;
        let mut min_f = f32::INFINITY;
        let mut max_f = f32::NEG_INFINITY;
        let mut diff_seed_count = 0usize;

        for yi in 0..20 {
            for xi in 0..20 {
                let x = xi as f32 * 0.37 - 2.1;
                let y = yi as f32 * 0.41 - 1.7;
                let s1 = simplex2d(x, y, 11);
                let s2 = simplex2d(x, y, 99);
                let f = fbm2d(x, y, 11, 3);

                assert_eq!(s1, simplex2d_f32(x, y, shader_seed(11)));
                assert_eq!(f, fbm2d_f32(x, y, shader_seed(11), 3));
                assert!((0.0..=1.0).contains(&s1) && s1.is_finite());
                assert!((0.0..=1.0).contains(&s2) && s2.is_finite());
                assert!((0.0..=1.0).contains(&f) && f.is_finite());

                min_s = min_s.min(s1);
                max_s = max_s.max(s1);
                min_f = min_f.min(f);
                max_f = max_f.max(f);
                if (s1 - s2).abs() > 1e-4 {
                    diff_seed_count += 1;
                }
            }
        }

        assert!(
            max_s - min_s > 0.4,
            "simplex range too narrow: {min_s}..{max_s}"
        );
        assert!(
            max_f - min_f > 0.2,
            "fbm range too narrow: {min_f}..{max_f}"
        );
        assert!(diff_seed_count > 350, "seeds should produce distinct noise");
        assert_eq!(simplex2d_f32(f32::NAN, 0.0, 1.0), 0.5);
    }
}
