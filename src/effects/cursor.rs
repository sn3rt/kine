//! Velocity-stretched cursor quad geometry (Neovide-style cursor smear for `forn` & `oxin`).

/// Configuration for [`CursorTrail::compute`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CursorTrail {
    /// Maximum smear length measured in multiples of the cursor cell dimension (default `4.0`).
    pub max_stretch: f32,
    /// Velocity-to-pixel smear gain in seconds (default `0.015`).
    pub velocity_scale: f32,
}

impl Default for CursorTrail {
    fn default() -> Self {
        Self {
            max_stretch: 4.0,
            velocity_scale: 0.015,
        }
    }
}

/// Velocity-stretched cursor quad (`corners` ordered `[TL, TR, BR, BL]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorQuad {
    /// Quad vertices `[top-left, top-right, bottom-right, bottom-left]` in pixel/layout units.
    pub corners: [[f32; 2]; 4],
    /// Magnitude of cursor velocity.
    pub speed: f32,
    /// Applied trail stretch expressed in multiples of cursor dimension (`0.0..=max_stretch`).
    pub stretch_factor: f32,
}

impl CursorTrail {
    /// Compute a velocity-stretched [`CursorQuad`] for cursor rectangle `(x, y, w, h)`
    /// moving at velocity `(vx, vy)` (e.g. from `Spring<2>::at(now)`).
    pub fn compute(&self, x: f32, y: f32, w: f32, h: f32, vx: f32, vy: f32) -> CursorQuad {
        let mut corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        let speed = vx.hypot(vy);

        if speed <= 1e-4 || w <= 0.0 || h <= 0.0 {
            return CursorQuad {
                corners,
                speed: 0.0,
                stretch_factor: 0.0,
            };
        }

        let nx = vx / speed;
        let ny = vy / speed;
        let cell_len = (nx.abs() * w + ny.abs() * h).max(1.0);
        let max_px = self.max_stretch.max(0.0) * cell_len;
        let stretch_px = (speed * self.velocity_scale.max(0.0)).min(max_px);
        let stretch_factor = stretch_px / cell_len;

        let cx = x + 0.5 * w;
        let cy = y + 0.5 * h;
        for corner in &mut corners {
            let dot = (corner[0] - cx) * nx + (corner[1] - cy) * ny;
            if dot < 0.0 {
                corner[0] -= nx * stretch_px;
                corner[1] -= ny * stretch_px;
            }
        }

        CursorQuad {
            corners,
            speed,
            stretch_factor,
        }
    }

    /// Convenience helper deriving velocity from `prev` and `curr` cursor positions
    /// with box `size = [w, h]` over `dt_secs`.
    pub fn from_step(
        &self,
        prev: [f32; 2],
        curr: [f32; 2],
        size: [f32; 2],
        dt_secs: f32,
    ) -> CursorQuad {
        if dt_secs <= 1e-6 {
            return self.compute(curr[0], curr[1], size[0], size[1], 0.0, 0.0);
        }
        self.compute(
            curr[0],
            curr[1],
            size[0],
            size[1],
            (curr[0] - prev[0]) / dt_secs,
            (curr[1] - prev[1]) / dt_secs,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_trail_identity_at_rest_and_clamped_stretch_in_motion() {
        let trail = CursorTrail::default();
        let rest = trail.compute(10.0, 20.0, 8.0, 16.0, 0.0, 0.0);
        assert_eq!(
            rest.corners,
            [[10.0, 20.0], [18.0, 20.0], [18.0, 36.0], [10.0, 36.0]]
        );
        assert_eq!(rest.speed, 0.0);
        assert_eq!(rest.stretch_factor, 0.0);

        // Moving right: leading TR/BR stay put, trailing TL/BL stretch left.
        let right = trail.compute(100.0, 20.0, 8.0, 16.0, 1000.0, 0.0);
        assert_eq!(right.corners[1], [108.0, 20.0]);
        assert_eq!(right.corners[2], [108.0, 36.0]);
        assert!(right.corners[0][0] < 100.0);
        assert!(right.corners[3][0] < 100.0);
        assert!(right.stretch_factor > 0.0 && right.stretch_factor <= trail.max_stretch);

        // Huge jump clamps cleanly at max_stretch.
        let jump = trail.compute(500.0, 20.0, 8.0, 16.0, 100_000.0, 0.0);
        assert!((jump.stretch_factor - trail.max_stretch).abs() < 1e-5);
    }
}
