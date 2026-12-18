//! Renderer-agnostic visual effects, deformation fields, and mesh sampling.

pub mod crt;
pub mod cursor;
pub mod dissolve;
pub mod ember;
pub mod fade;
pub mod jelly;
pub mod origami;
pub mod rain;
pub mod shockwave;
pub mod suction;
pub mod vortex;

/// Result of evaluating a normalized deformation/effect field at UV `(u, v) in 0..=1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeformSample {
    /// Displaced normalized horizontal coordinate (may extend outside `0..=1` during wobble/suction).
    pub u: f32,
    /// Displaced normalized vertical coordinate (may extend outside `0..=1` during wobble/suction).
    pub v: f32,
    /// Opacity multiplier in `0.0..=1.0` (`0.0` = clipped or evaporated).
    pub alpha: f32,
    /// Optional brightness/glow/edge-heat signal in `0.0..=1.0` (e.g. CRT flash, ember rim, ripple).
    pub heat: f32,
    /// Optional surface shading multiplier in `0.0..=1.0` (e.g. Origami fold lighting).
    pub shade: f32,
}

impl DeformSample {
    /// Unmodified sample at `(u, v)` with full opacity, zero heat, and neutral shading.
    #[inline]
    pub const fn identity(u: f32, v: f32) -> Self {
        Self {
            u,
            v,
            alpha: 1.0,
            heat: 0.0,
            shade: 1.0,
        }
    }

    /// Fully transparent/evaporated sample at `(u, v)`.
    #[inline]
    pub const fn gone(u: f32, v: f32) -> Self {
        Self {
            u,
            v,
            alpha: 0.0,
            heat: 0.0,
            shade: 1.0,
        }
    }
}

/// Normalized `(u, v) -> DeformSample` deformation and shading field.
///
/// Implemented uniformly by spatial effects so they drive GLES2 subdivided meshes
/// (`oxin`), wgpu instances/meshes (`forn`), and TUI cell grids (`krax`, `buff`).
pub trait DeformField {
    /// Sample the field at normalized `(u, v)` in `0.0..=1.0` and progress `t` in `0.0..=1.0`.
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample;

    /// Sample a `(cols + 1) × (rows + 1)` row-major vertex grid ready for GPU
    /// triangle meshes or TUI cell-center mapping.
    fn sample_mesh(&self, cols: usize, rows: usize, t: f32) -> Vec<DeformSample> {
        let mut out = Vec::with_capacity((cols + 1) * (rows + 1));
        for r in 0..=rows {
            let v = if rows == 0 {
                0.0
            } else {
                r as f32 / rows as f32
            };
            for c in 0..=cols {
                let u = if cols == 0 {
                    0.0
                } else {
                    c as f32 / cols as f32
                };
                out.push(self.sample(u, v, t));
            }
        }
        out
    }
}

/// Subdivided 2D vertex grid sampled from a [`DeformField`].
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh2D {
    pub cols: usize,
    pub rows: usize,
    pub samples: Vec<DeformSample>,
}

impl Mesh2D {
    /// Sample `field` onto a `cols × rows` cell grid (`(cols + 1) × (rows + 1)` vertices).
    pub fn sample<F: DeformField + ?Sized>(field: &F, cols: usize, rows: usize, t: f32) -> Self {
        Self {
            cols,
            rows,
            samples: field.sample_mesh(cols, rows, t),
        }
    }

    /// Fetch vertex `(col, row)` where `0 <= col <= cols` and `0 <= row <= rows`.
    #[inline]
    pub fn get(&self, col: usize, row: usize) -> Option<DeformSample> {
        if col <= self.cols && row <= self.rows {
            Some(self.samples[row * (self.cols + 1) + col])
        } else {
            None
        }
    }

    /// Generate triangle list indices (`6 * cols * rows` entries) for GPU drawing.
    pub fn triangle_indices(&self) -> Vec<u32> {
        let stride = (self.cols + 1) as u32;
        let mut indices = Vec::with_capacity(self.cols * self.rows * 6);
        for r in 0..self.rows as u32 {
            for c in 0..self.cols as u32 {
                let tl = r * stride + c;
                let tr = tl + 1;
                let bl = (r + 1) * stride + c;
                let br = bl + 1;
                indices.extend_from_slice(&[tl, tr, bl, tr, br, bl]);
            }
        }
        indices
    }
}

/// Concrete [`DeformField`] dispatch enum covering every [`crate::config::AnimStyle`]
/// where [`crate::config::AnimStyle::supports_deform_field`] is `true`.
///
/// Lets `oxin`, `krax`, `buff`, and `forn` share identical canonical defaults for
/// all spatial deformation transitions without duplicating `match` boilerplate,
/// while still allowing callers to override individual structs when needed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DeformEffect {
    Suction(suction::Suction),
    Crt(crt::CrtCollapse),
    Origami(origami::Origami),
    Ember(ember::Ember),
    Shockwave(shockwave::Shockwave),
    Vortex(vortex::Vortex),
}

impl DeformEffect {
    /// Construct the default [`DeformEffect`] for `style` using `seed`, or `None`
    /// for non-`DeformField` styles (`Rain`, `Dissolve`, `Fade`).
    pub fn from_style(style: crate::config::AnimStyle, seed: u32) -> Option<Self> {
        use crate::config::AnimStyle;
        match style {
            AnimStyle::Suction => Some(Self::Suction(suction::Suction::default())),
            AnimStyle::Crt => Some(Self::Crt(crt::CrtCollapse::default())),
            AnimStyle::Origami => Some(Self::Origami(origami::Origami::default())),
            AnimStyle::Ember => Some(Self::Ember(ember::Ember {
                seed,
                ..Default::default()
            })),
            AnimStyle::Shockwave => Some(Self::Shockwave(shockwave::Shockwave::default())),
            AnimStyle::Vortex => Some(Self::Vortex(vortex::Vortex::default())),
            AnimStyle::Rain | AnimStyle::Dissolve | AnimStyle::Fade => None,
        }
    }
}

impl DeformField for DeformEffect {
    #[inline]
    fn sample(&self, u: f32, v: f32, t: f32) -> DeformSample {
        match self {
            Self::Suction(fx) => fx.sample(u, v, t),
            Self::Crt(fx) => fx.sample(u, v, t),
            Self::Origami(fx) => fx.sample(u, v, t),
            Self::Ember(fx) => fx.sample(u, v, t),
            Self::Shockwave(fx) => fx.sample(u, v, t),
            Self::Vortex(fx) => fx.sample(u, v, t),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AnimStyle;

    #[test]
    fn deform_effect_matches_supports_deform_field_and_transition_rule() {
        for style in AnimStyle::ALL {
            let fx = DeformEffect::from_style(style, 42);
            assert_eq!(fx.is_some(), style.supports_deform_field(), "{style:?}");
            if let Some(fx) = fx {
                assert_eq!(
                    fx.sample(0.3, 0.7, 0.0),
                    DeformSample::identity(0.3, 0.7),
                    "{style:?} at t=0"
                );
                let end = fx.sample(0.3, 0.7, 1.0);
                if style.is_transition() {
                    assert_eq!(end.alpha, 0.0, "{style:?} transition should be gone at t=1");
                } else {
                    assert_eq!(end.alpha, 1.0, "{style:?} pulse should stay intact at t=1");
                }
            }
        }
    }
}
