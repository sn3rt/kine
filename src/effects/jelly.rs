//! Velocity-driven elastic wobble and shear field (Compiz-style wobbly windows).

use super::{DeformField, DeformSample};

/// Elastic wobble deformation driven by live normalized velocity `(vx, vy)`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Jelly {
    /// Current velocity in normalized units per second (e.g. from `Spring::at(now).1`).
    pub velocity: (f32, f32),
    /// Velocity-to-bend scaling factor (default `0.15`).
    pub strength: f32,
    /// Maximum UV bend displacement (default `0.25`).
    pub max_bend: f32,
}

impl Default for Jelly {
    fn default() -> Self {
        Self {
            velocity: (0.0, 0.0),
            strength: 0.15,
            max_bend: 0.25,
        }
    }
}

impl Jelly {
    /// Evaluate wobble directly at full strength (`t = 1.0`) for live spring velocity.
    #[inline]
    pub fn sample_uv(&self, u: f32, v: f32) -> DeformSample {
        self.sample(u, v, 1.0)
    }
}

impl DeformField for Jelly {
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        let (vx, vy) = self.velocity;
        if !t.is_finite() || !u.is_finite() || !v.is_finite() || !vx.is_finite() || !vy.is_finite()
        {
            return DeformSample::identity(u, v);
        }
        let scale = t.clamp(0.0, 1.0);
        if scale <= 0.0 || (vx == 0.0 && vy == 0.0) {
            return DeformSample::identity(u, v);
        }

        let cap = self.max_bend.abs();
        let bx = (vx * self.strength * scale).clamp(-cap, cap);
        let by = (vy * self.strength * scale).clamp(-cap, cap);

        // Edges further from center and trailing behind the motion front lag quadratically.
        let v_edge = (2.0 * v - 1.0).powi(2);
        let u_edge = (2.0 * u - 1.0).powi(2);
        let u_trail = if vx >= 0.0 {
            (1.0 - u).powi(2)
        } else {
            u.powi(2)
        };
        let v_trail = if vy >= 0.0 {
            (1.0 - v).powi(2)
        } else {
            v.powi(2)
        };

        let du = -bx * (0.5 * v_edge + 0.5 * u_trail);
        let dv = -by * (0.5 * u_edge + 0.5 * v_trail);

        DeformSample {
            u: u + du,
            v: v + dv,
            alpha: 1.0,
            heat: 0.0,
            shade: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jelly_identity_at_rest_and_bends_with_velocity() {
        let rest = Jelly::default();
        assert_eq!(
            rest.sample_uv(0.25, 0.75),
            DeformSample::identity(0.25, 0.75)
        );

        let moving = Jelly {
            velocity: (2.0, -1.0),
            ..Default::default()
        };
        assert_eq!(
            moving.sample(0.25, 0.75, 0.0),
            DeformSample::identity(0.25, 0.75)
        );

        let bent = moving.sample_uv(0.0, 0.0);
        assert!(bent.u < 0.0, "trailing corner lags behind +vx");
        assert!(bent.v > 0.0, "trailing corner lags behind -vy");
        assert_eq!(
            moving.sample(0.25, 0.75, f32::NAN),
            DeformSample::identity(0.25, 0.75)
        );
        assert_eq!(moving.sample_mesh(4, 4, 1.0).len(), 25);
    }
}
