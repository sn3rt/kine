//! Deterministic hashing, seed generation, and pure-Rust 2D Simplex / fBm noise.
//!
//! Preserves the exact `lowbias32` and `splitmix64` hash formulas used by
//! `oxin`, `krax`, and `buff` so effect choreography matches cell-for-cell.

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

/// 12 unit-length 2D gradients evenly distributed around the unit circle.
const GRAD2: [[f32; 2]; 12] = [
    [1.0, 0.0],
    [0.866_025_4, 0.5],
    [0.5, 0.866_025_4],
    [0.0, 1.0],
    [-0.5, 0.866_025_4],
    [-0.866_025_4, 0.5],
    [-1.0, 0.0],
    [-0.866_025_4, -0.5],
    [-0.5, -0.866_025_4],
    [0.0, -1.0],
    [0.5, -0.866_025_4],
    [0.866_025_4, -0.5],
];

#[inline]
fn grad_dot(seed: u32, ix: i32, iy: i32, dx: f32, dy: f32) -> f32 {
    let h = hash32(
        seed ^ (ix as u32)
            .wrapping_mul(0x27d4_eb2d)
            .wrapping_add((iy as u32).wrapping_mul(0x1656_67b1)),
    );
    let g = GRAD2[(h as usize) % GRAD2.len()];
    g[0] * dx + g[1] * dy
}

/// Pure-Rust 2D Simplex noise normalized into `0.0..=1.0`.
///
/// Uses [`hash32`] directly for lattice gradient selection, supporting any
/// arbitrary `seed` with zero static permutation tables.
pub fn simplex2d(x: f32, y: f32, seed: u32) -> f32 {
    const F2: f32 = 0.366_025_4; // 0.5 * (sqrt(3.0) - 1.0)
    const G2: f32 = 0.211_324_87; // (3.0 - sqrt(3.0)) / 6.0

    let s = (x + y) * F2;
    let i = (x + s).floor() as i32;
    let j = (y + s).floor() as i32;

    let t = (i + j) as f32 * G2;
    let x0 = x - (i as f32 - t);
    let y0 = y - (j as f32 - t);

    let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };

    let x1 = x0 - i1 as f32 + G2;
    let y1 = y0 - j1 as f32 + G2;
    let x2 = x0 - 1.0 + 2.0 * G2;
    let y2 = y0 - 1.0 + 2.0 * G2;

    let mut n = 0.0f32;

    let t0 = 0.5 - x0 * x0 - y0 * y0;
    if t0 > 0.0 {
        let t2 = t0 * t0;
        n += t2 * t2 * grad_dot(seed, i, j, x0, y0);
    }

    let t1 = 0.5 - x1 * x1 - y1 * y1;
    if t1 > 0.0 {
        let t2 = t1 * t1;
        n += t2 * t2 * grad_dot(seed, i + i1, j + j1, x1, y1);
    }

    let t2 = 0.5 - x2 * x2 - y2 * y2;
    if t2 > 0.0 {
        let tt = t2 * t2;
        n += tt * tt * grad_dot(seed, i + 1, j + 1, x2, y2);
    }

    // With unit-length gradients, theoretical extrema are ~±0.0101; 99.0 maps cleanly to [-1, 1].
    (0.5 + 0.5 * (99.0 * n)).clamp(0.0, 1.0)
}

/// Fractal Brownian motion built on [`simplex2d`], stacking `1..=6` octaves
/// with lacunarity `2.0` and gain `0.5`, normalized to `0.0..=1.0`.
pub fn fbm2d(x: f32, y: f32, seed: u32, octaves: u8) -> f32 {
    let count = octaves.clamp(1, 6);
    let mut freq = 1.0f32;
    let mut amp = 1.0f32;
    let mut sum = 0.0f32;
    let mut norm = 0.0f32;

    for oct in 0..count {
        let oct_seed = seed.wrapping_add(u32::from(oct).wrapping_mul(0x9e37_79b9));
        sum += simplex2d(x * freq, y * freq, oct_seed) * amp;
        norm += amp;
        freq *= 2.0;
        amp *= 0.5;
    }

    (sum / norm).clamp(0.0, 1.0)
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
    fn simplex_and_fbm_are_bounded_non_constant_and_seed_distinct() {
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
                let f = fbm2d(x, y, 11, 4);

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
    }
}
