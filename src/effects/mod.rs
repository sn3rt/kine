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
