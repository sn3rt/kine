//! Classic two-stage CRT power-off scanline collapse effect.

use std::f32::consts::PI;

use super::{DeformField, DeformSample};

/// Two-stage CRT power-off collapse parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CrtCollapse {
    /// Progress threshold between vertical squash and horizontal collapse (default `0.55`).
    pub split_t: f32,
    /// Minimum vertical thickness of the collapsed scanline (default `0.02`).
    pub min_line_thickness: f32,
}

impl Default for CrtCollapse {
    fn default() -> Self {
        Self {
            split_t: 0.55,
            min_line_thickness: 0.02,
        }
    }
}

/// Summary frame state for CRT power-off rendering (shader uniforms or TUI quantization).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrtFrame {
    pub scale_x: f32,
    pub scale_y: f32,
    pub brightness: f32,
    pub scanline_intensity: f32,
    pub dot_glow: f32,
    pub alpha: f32,
}

impl CrtCollapse {
    /// Compute the scalar CRT collapse frame state at progress `t` in `0.0..=1.0`.
    pub fn frame(&self, t: f32) -> CrtFrame {
        let split = self.split_t.clamp(0.05, 0.95);
        let min_h = self.min_line_thickness.clamp(0.001, 0.5);

        if !t.is_finite() {
            return CrtFrame {
                scale_x: 0.0,
                scale_y: min_h,
                brightness: 0.0,
                scanline_intensity: 0.0,
                dot_glow: 0.0,
                alpha: 0.0,
            };
        }

        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return CrtFrame {
                scale_x: 1.0,
                scale_y: 1.0,
                brightness: 1.0,
                scanline_intensity: 0.0,
                dot_glow: 0.0,
                alpha: 1.0,
            };
        }
        if t >= 1.0 {
            return CrtFrame {
                scale_x: 0.0,
                scale_y: min_h,
                brightness: 0.0,
                scanline_intensity: 0.0,
                dot_glow: 0.0,
                alpha: 0.0,
            };
        }

        if t <= split {
            let p = t / split;
            let e = 1.0 - (1.0 - p).powi(3);
            CrtFrame {
                scale_x: 1.0 + 0.06 * e,
                scale_y: 1.0 + (min_h - 1.0) * e,
                brightness: 1.0 + e,
                scanline_intensity: e,
                dot_glow: 0.0,
                alpha: 1.0,
            }
        } else {
            let p = (t - split) / (1.0 - split);
            let e = p * p;
            let dot_glow = (p * PI).sin().max(0.0);
            CrtFrame {
                scale_x: 1.06 * (1.0 - e),
                scale_y: min_h * (1.0 - 0.5 * e),
                brightness: 2.0 * (1.0 - p) + 0.6 * dot_glow,
                scanline_intensity: 1.0 - p,
                dot_glow,
                alpha: (1.0 - e).clamp(0.0, 1.0),
            }
        }
    }
}

impl DeformField for CrtCollapse {
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        if !t.is_finite() || !u.is_finite() || !v.is_finite() {
            return DeformSample::gone(0.5, 0.5);
        }
        let f = self.frame(t);
        if t <= 0.0 {
            return DeformSample::identity(u, v);
        }
        let out_u = 0.5 + (u - 0.5) * f.scale_x;
        let out_v = 0.5 + (v - 0.5) * f.scale_y;

        // Concentrate Stage 2's phosphor flash radially at the screen center (0.5, 0.5).
        let center_dist = ((u - 0.5).hypot(v - 0.5) * 2.0).clamp(0.0, 1.0);
        let center_spot = f.dot_glow * (1.0 - center_dist).powi(2);
        let line_heat = (f.brightness - 1.0).clamp(0.0, 1.0) * (1.0 - 0.5 * f.dot_glow);
        let heat = line_heat.max(center_spot).clamp(0.0, 1.0);

        DeformSample {
            u: out_u,
            v: out_v,
            alpha: f.alpha,
            heat,
            shade: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crt_two_stage_progression_center_dot_and_nan() {
        let crt = CrtCollapse::default();
        assert_eq!(crt.sample(0.1, 0.9, 0.0), DeformSample::identity(0.1, 0.9));
        assert_eq!(crt.sample(0.1, 0.9, f32::NAN).alpha, 0.0);

        let mid_stage1 = crt.frame(0.55);
        assert!(mid_stage1.scale_x > 1.05);
        assert!((mid_stage1.scale_y - crt.min_line_thickness).abs() < 1e-4);
        assert!((mid_stage1.brightness - 2.0).abs() < 1e-4);

        let mid_stage2 = crt.frame(0.775);
        assert!(mid_stage2.dot_glow > 0.9);
        assert!(mid_stage2.scale_x < 1.0);

        // Center phosphor dot glows brighter than outer corners during Stage 2.
        let center = crt.sample(0.5, 0.5, 0.775);
        let edge = crt.sample(0.0, 0.5, 0.775);
        assert!(
            center.heat > edge.heat,
            "center={} edge={}",
            center.heat,
            edge.heat
        );

        let end = crt.sample(0.1, 0.9, 1.0);
        assert_eq!(end.alpha, 0.0);
        assert_eq!(crt.sample_mesh(6, 4, 0.6).len(), 35);
    }
}
