//! Radial swirl and inward vortex collapse effect.

use std::f32::consts::TAU;

use super::{DeformField, DeformSample};

/// Radial swirl + inward pull collapse parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Vortex {
    /// Normalized swirl center `(cx, cy)` (default `(0.5, 0.5)`).
    pub center: (f32, f32),
    /// Total twist in full turns (radians = `turns * TAU`, default `1.5`).
    pub turns: f32,
    /// Inward radial collapse strength in `0.0..=1.0` (default `1.0`).
    pub pull: f32,
}

impl Default for Vortex {
    fn default() -> Self {
        Self {
            center: (0.5, 0.5),
            turns: 1.5,
            pull: 1.0,
        }
    }
}

impl DeformField for Vortex {
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        let (cx, cy) = self.center;
        if !t.is_finite() || !u.is_finite() || !v.is_finite() {
            return DeformSample::gone(cx, cy);
        }
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return DeformSample::identity(u, v);
        }
        if t >= 1.0 {
            let pull = self.pull.clamp(0.0, 1.0);
            return DeformSample::gone(cx + (u - cx) * (1.0 - pull), cy + (v - cy) * (1.0 - pull));
        }

        let dx = u - cx;
        let dy = v - cy;
        let r = dx.hypot(dy);

        let angle = self.turns * TAU * t.powf(1.4) * (1.0 - 0.5 * r.min(1.0));
        let shrink = (1.0 - t.powf(1.6) * self.pull.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let (sin_a, cos_a) = angle.sin_cos();

        let rx = (dx * cos_a - dy * sin_a) * shrink;
        let ry = (dx * sin_a + dy * cos_a) * shrink;
        let alpha = (1.0 - t.powf(1.8)).clamp(0.0, 1.0);

        DeformSample {
            u: cx + rx,
            v: cy + ry,
            alpha,
            heat: 0.0,
            shade: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vortex_endpoints_and_swirl() {
        let fx = Vortex::default();
        assert_eq!(fx.sample(0.8, 0.5, 0.0), DeformSample::identity(0.8, 0.5));
        assert_eq!(fx.sample(0.8, 0.5, f32::NAN).alpha, 0.0);

        let mid = fx.sample(0.8, 0.5, 0.5);
        assert!(mid.u.is_finite() && mid.v.is_finite());
        assert!(
            (mid.v - 0.5).abs() > 1e-3,
            "point should swirl off horizontal"
        );

        let end = fx.sample(0.8, 0.5, 1.0);
        assert_eq!(end.alpha, 0.0);
        assert!((end.u - 0.5).abs() < 1e-5 && (end.v - 0.5).abs() < 1e-5);
        assert_eq!(fx.sample_mesh(4, 4, 0.5).len(), 25);
    }
}
