//! 2D Simplex / fBm noise ember burn & dissolve with glowing rim and upward drift.
//!
//! Uses the exact same `mod289` Simplex noise (`fbm2d_f32` / `simplex2d_f32` with
//! [`shader_seed`]) as `kine::shaders::{wgsl,gles2}::EMBER_DISSOLVE` so CPU (`buff`,
//! `krax`) and GPU (`oxin`, `forn`) produce identical burn patterns for the same seed.
//!
//! Note on coordinate direction:
//! - [`DeformField::sample`] returns **forward** destination UVs (`v - drift * local²`)
//!   describing where a source cell moves.
//! - The GPU fragment shaders (`kine_ember`) return **backward/pull** sample UVs
//!   (`v + drift * local²`) for texture sampling, producing the same upward visual drift.

use std::f32::consts::PI;

use crate::hash::{fbm2d_f32, shader_seed, simplex2d_f32};

use super::{DeformField, DeformSample};

/// Noise-driven ember dissolve field. Pair `DeformSample::heat` with [`crate::color::ember_ramp`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Ember {
    /// Deterministic noise seed (folded via [`shader_seed`] for exact CPU/GPU parity).
    pub seed: u32,
    /// Noise frequency scale across normalized UV space (default `4.5`).
    pub scale: f32,
    /// Width of the glowing burning rim in normalized progress units (default `0.14`).
    pub edge_width: f32,
    /// Directional burn bias `(dx, dy)` (default `(0.0, -0.35)` for bottom-up burn).
    pub direction: (f32, f32),
    /// Upward ember drift distance in normalized V coordinates (default `0.18`).
    pub drift: f32,
}

impl Default for Ember {
    fn default() -> Self {
        Self {
            seed: 0,
            scale: 4.5,
            edge_width: 0.14,
            direction: (0.0, -0.35),
            drift: 0.18,
        }
    }
}

impl Ember {
    /// Folded float seed to pass as the `seed` uniform to `kine_ember` / `kine_ember_mask`.
    #[inline]
    pub fn gpu_seed(&self) -> f32 {
        shader_seed(self.seed)
    }
}

impl DeformField for Ember {
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        if !t.is_finite() || !u.is_finite() || !v.is_finite() {
            return DeformSample::gone(u, v);
        }
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return DeformSample::identity(u, v);
        }
        if t >= 1.0 {
            return DeformSample::gone(u, v - self.drift);
        }

        let s = self.gpu_seed();
        let noise = fbm2d_f32(u * self.scale, v * self.scale, s, 3);
        let bias = self.direction.0 * (u - 0.5) + self.direction.1 * (v - 0.5);
        let threshold = (noise + bias).clamp(0.0, 1.0);

        let ew = self.edge_width.max(1e-3);
        let front = t * (1.0 + ew);

        if front <= threshold {
            return DeformSample::identity(u, v);
        }
        if front >= threshold + ew {
            return DeformSample::gone(u, v - self.drift);
        }

        let local = ((front - threshold) / ew).clamp(0.0, 1.0);
        let alpha = (1.0 - local * local).clamp(0.0, 1.0);
        let heat = (local * PI).sin().clamp(0.0, 1.0);

        // Organic turbulent curl using the same `s + 41.1` offset as WGSL/GLES2 `kine_ember`.
        let curl = simplex2d_f32(
            u * self.scale * 1.3 + 17.3,
            v * self.scale * 1.3 + 31.7,
            s + 41.1,
        );
        let out_u = u + (curl - 0.5) * self.drift * 0.45 * local * local;
        let out_v = v - self.drift * local * local;

        DeformSample {
            u: out_u,
            v: out_v,
            alpha,
            heat,
            shade: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ember_endpoints_nan_and_burning_edge() {
        let fx = Ember {
            seed: 42,
            ..Default::default()
        };
        assert_eq!(fx.sample(0.3, 0.7, 0.0), DeformSample::identity(0.3, 0.7));
        assert_eq!(fx.sample(0.3, 0.7, 1.0).alpha, 0.0);
        assert_eq!(fx.sample(0.3, 0.7, f32::NAN).alpha, 0.0);
        assert!((0.0..16.0).contains(&fx.gpu_seed()));

        let mesh = fx.sample_mesh(12, 12, 0.5);
        assert_eq!(mesh.len(), 13 * 13);
        assert!(
            mesh.iter().any(|s| s.heat > 0.2),
            "expected glowing ember rim"
        );
        assert!(mesh.iter().any(|s| s.alpha == 0.0), "expected burned cells");
        assert!(mesh.iter().any(|s| s.alpha == 1.0), "expected intact cells");
    }
}
