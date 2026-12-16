//! Multi-panel accordion origami fold / unfold with alternating panel shading.

use std::f32::consts::FRAC_PI_2;

use super::{DeformField, DeformSample};

/// Multi-panel accordion fold deformation.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Origami {
    /// Number of alternating mountain/valley fold panels (default `4`).
    pub panels: u8,
    /// `true` folds horizontally along X; `false` folds vertically along Y.
    pub horizontal: bool,
    /// Perspective foreshortening strength along the orthogonal axis (default `0.25`).
    pub perspective: f32,
}

impl Default for Origami {
    fn default() -> Self {
        Self {
            panels: 4,
            horizontal: true,
            perspective: 0.25,
        }
    }
}

impl DeformField for Origami {
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        if !t.is_finite() || !u.is_finite() || !v.is_finite() {
            return DeformSample::gone(0.5, 0.5);
        }
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return DeformSample::identity(u, v);
        }

        let panel_count = usize::from(self.panels.max(1));
        let n = panel_count as f32;
        let (sin_t, cos_t) = if t >= 1.0 {
            (1.0, 0.0)
        } else {
            (t * FRAC_PI_2).sin_cos()
        };

        let (primary, ortho) = if self.horizontal { (u, v) } else { (v, u) };
        let scaled = (primary * n).clamp(0.0, n);
        let idx = (scaled.floor() as usize).min(panel_count - 1);
        let local = (scaled - idx as f32).clamp(0.0, 1.0);

        let depth = if idx.is_multiple_of(2) {
            local
        } else {
            1.0 - local
        };
        let out_primary = 0.5 + (primary - 0.5) * cos_t;
        let persp = (1.0 - self.perspective * sin_t * depth).clamp(0.1, 1.5);
        let out_ortho = 0.5 + (ortho - 0.5) * persp;

        // Strong directional mountain-vs-valley shading so accordion facets read clearly
        // in both terminals and flat 2D quads (both equal 1.0 at t = 0).
        let shade = if idx.is_multiple_of(2) {
            0.78 + 0.22 * cos_t
        } else {
            0.22 + 0.78 * cos_t
        };
        let alpha = if t >= 1.0 {
            0.0
        } else {
            let fade = ((t - 0.85) / 0.15).clamp(0.0, 1.0);
            (1.0 - fade).clamp(0.0, 1.0)
        };

        let (out_u, out_v) = if self.horizontal {
            (out_primary, out_ortho)
        } else {
            (out_ortho, out_primary)
        };

        DeformSample {
            u: out_u,
            v: out_v,
            alpha,
            heat: 0.0,
            shade,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origami_identity_shading_nan_and_collapse() {
        let fx = Origami::default();
        assert_eq!(fx.sample(0.1, 0.2, 0.0), DeformSample::identity(0.1, 0.2));
        assert_eq!(fx.sample(0.1, 0.2, f32::NAN).alpha, 0.0);

        let even = fx.sample(0.12, 0.5, 0.5);
        let odd = fx.sample(0.37, 0.5, 0.5);
        assert!(
            even.shade - odd.shade > 0.15,
            "alternating panels should have clear shading contrast: {} vs {}",
            even.shade,
            odd.shade
        );

        let end = fx.sample(0.12, 0.5, 1.0);
        assert_eq!(end.alpha, 0.0);
        assert!((end.u - 0.5).abs() < 1e-5);
        assert_eq!(fx.sample_mesh(8, 2, 0.5).len(), 27);
    }
}
