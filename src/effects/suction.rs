//! macOS Genie / funnel suction collapse toward an anchor point `(ax, ay)`.

use std::f32::consts::PI;

use super::{DeformField, DeformSample};

/// Funnel/genie suction deformation toward a normalized anchor `(ax, ay)`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Suction {
    /// Normalized anchor point (e.g. `(0.5, 1.0)` for bottom-center dock/bar).
    pub anchor: (f32, f32),
    /// Horizontal funnel pinch strength in `0.0..=1.0` (default `0.85`).
    pub pinch: f32,
}

impl Default for Suction {
    fn default() -> Self {
        Self {
            anchor: (0.5, 1.0),
            pinch: 0.85,
        }
    }
}

#[inline]
fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl DeformField for Suction {
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        let (ax, ay) = self.anchor;
        if !t.is_finite() || !u.is_finite() || !v.is_finite() {
            return DeformSample::gone(ax, ay);
        }
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return DeformSample::identity(u, v);
        }
        if t >= 1.0 {
            return DeformSample::gone(ax, ay);
        }

        // Stage 1 (0..0.45): bend side edges into a smooth cosine funnel toward anchor.0.
        let s1 = smoothstep(t / 0.45);
        let prox = 1.0 - (v - ay).abs().clamp(0.0, 1.0);
        let curve = 0.5 - 0.5 * (prox * PI).cos();

        // Stage 2: rows nearer the anchor enter the funnel slightly ahead of distant rows.
        let s2 = smoothstep((t - 0.28) / 0.72);
        let v_pull = smoothstep((t - 0.22 * (1.0 - prox)) / (1.0 - 0.22 * (1.0 - prox)));

        // Smooth probabilistic blend avoids any sharp slope crease between funnel and slide.
        let funnel = s1 * curve * self.pinch.clamp(0.0, 1.0);
        let pinch_amt = (funnel + (1.0 - funnel) * s2).clamp(0.0, 1.0);

        let out_u = u + (ax - u) * pinch_amt;
        let out_v = v + (ay - v) * v_pull;
        let fade = ((t - 0.65) / 0.35).clamp(0.0, 1.0);
        let alpha = (1.0 - fade * fade).clamp(0.0, 1.0);

        DeformSample {
            u: out_u,
            v: out_v,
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
    fn suction_endpoints_nan_and_mesh() {
        let fx = Suction::default();
        assert_eq!(fx.sample(0.2, 0.3, 0.0), DeformSample::identity(0.2, 0.3));
        let end = fx.sample(0.2, 0.3, 1.0);
        assert_eq!(end.alpha, 0.0);
        assert_eq!((end.u, end.v), fx.anchor);
        assert_eq!(fx.sample(0.2, 0.3, f32::NAN).alpha, 0.0);

        // Rows closer to anchor pinch narrower than distant rows mid-funnel.
        let near = fx.sample(0.0, 0.9, 0.35);
        let far = fx.sample(0.0, 0.1, 0.35);
        assert!(near.u > far.u, "near row should pull closer to anchor.0");

        let mesh = fx.sample_mesh(8, 8, 0.5);
        assert_eq!(mesh.len(), 9 * 9);
        for s in mesh {
            assert!(s.u.is_finite() && s.v.is_finite() && s.alpha.is_finite());
        }
    }
}
