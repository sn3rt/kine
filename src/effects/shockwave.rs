//! Expanding radial shockwave ripple (visual bell, focus ping, alert pulse).

use super::{DeformField, DeformSample};

/// Radial shockwave ripple parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Shockwave {
    /// Normalized ripple origin `(ox, oy)` (default `(0.5, 0.5)`).
    pub origin: (f32, f32),
    /// Ring half-width in normalized UV units (default `0.14`).
    pub width: f32,
    /// Maximum radial UV push amplitude (default `0.04`).
    pub amplitude: f32,
}

impl Default for Shockwave {
    fn default() -> Self {
        Self {
            origin: (0.5, 0.5),
            width: 0.14,
            amplitude: 0.04,
        }
    }
}

impl DeformField for Shockwave {
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        if !t.is_finite() || !u.is_finite() || !v.is_finite() {
            return DeformSample::identity(u, v);
        }
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 || t >= 1.0 {
            return DeformSample::identity(u, v);
        }

        let dx = u - self.origin.0;
        let dy = v - self.origin.1;
        let dist = dx.hypot(dy);
        let radius = t * 1.45;
        let w = self.width.max(1e-3);
        let delta = (dist - radius).abs();
        if delta >= w {
            return DeformSample::identity(u, v);
        }

        let x = 1.0 - delta / w;
        let bell = x * x * (3.0 - 2.0 * x);
        let decay = (1.0 - t) * (1.0 - t);
        let ramp = (t / 0.05).min(1.0);
        let env = bell * decay * ramp;

        let (nx, ny) = if dist > 1e-6 {
            (dx / dist, dy / dist)
        } else {
            (0.0, 0.0)
        };

        DeformSample {
            u: u + nx * self.amplitude * env,
            v: v + ny * self.amplitude * env,
            alpha: 1.0,
            heat: env.clamp(0.0, 1.0),
            shade: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shockwave_identity_at_endpoints_and_ring_pulse_midway() {
        let fx = Shockwave::default();
        assert_eq!(fx.sample(0.5, 0.5, 0.0), DeformSample::identity(0.5, 0.5));
        assert_eq!(fx.sample(0.7, 0.5, 1.0), DeformSample::identity(0.7, 0.5));
        assert_eq!(
            fx.sample(0.7, 0.5, f32::NAN),
            DeformSample::identity(0.7, 0.5)
        );

        // At t = 0.2, radius = 0.29 -> point at (0.79, 0.5) sits right on the ring.
        let hit = fx.sample(0.79, 0.5, 0.2);
        assert!(hit.u > 0.79 && hit.heat > 0.5 && hit.alpha == 1.0);
        assert_eq!(fx.sample_mesh(5, 5, 0.2).len(), 36);
    }
}
