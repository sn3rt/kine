//! Unified Upward Matrix Dissolve with exact `buff` and `krax` parity.
//!
//! Each cell's schedule depends purely on the run seed and its `(col, row)`
//! coordinate—never on cell contents—so animations remain rock-steady even
//! while underlying content changes, and reverse cleanly via `1.0 - t`.

use crate::color::{lerp_f32, premultiply, RgbF32, RgbaF32};
use crate::effects::rain::{GLYPH_H, GLYPH_SCALE, GLYPH_W};
use crate::hash::{mix64, unit64};
use crate::spring::RectI32;

/// Number of hand-drawn 5×7 glyphs in `rain::atlas()` used by [`DissolveField::pixel_frame`].
const BITMAP_GLYPH_COUNT: usize = 33;
/// Index of the `.` glyph in `rain::atlas()` used for the final evaporation stage.
const DOT_GLYPH_INDEX: usize = 29;

#[inline]
fn edge(i: i32, n: i32, size: i32) -> i32 {
    (i64::from(i) * i64::from(size) / i64::from(n)) as i32
}

/// Shimmer glyphs while cells lift upward (`krax` & `buff`).
pub const DISSOLVE_GLYPHS: [char; 41] = [
    'ｱ', 'ｲ', 'ｳ', 'ｴ', 'ｵ', 'ｶ', 'ｷ', 'ｸ', 'ｹ', 'ｺ', 'ｻ', 'ｼ', 'ｽ', 'ｾ', 'ｿ', 'ﾀ', 'ﾁ', 'ﾂ', 'ﾃ',
    'ﾄ', 'ﾅ', 'ﾆ', 'ﾇ', 'ﾈ', 'ﾉ', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C',
    'D', 'E', 'F',
];

/// Final evaporation shade/dot ramp before a cell disappears.
pub const FADE_GLYPHS: [char; 4] = ['▓', '▒', '░', '·'];

/// Visibility squared-RGB cutoff used by `buff` and `krax` (`<= 18` is invisible).
pub const VISIBILITY_DIST_SQ: u32 = 18;

/// Configuration for [`DissolveField`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DissolveConfig {
    /// Maximum number of wake trail rows emitted below an ascending cell (default `3`).
    pub trail_length: u8,
    /// Blend strength toward accent tint during lift in `0.0..=1.0` (default `0.72`).
    pub tint_strength: f32,
    /// Whether ascending cells shimmer into Matrix/fade glyphs (default `true`).
    pub glitch: bool,
}

impl Default for DissolveConfig {
    fn default() -> Self {
        Self {
            trail_length: 3,
            tint_strength: 0.72,
            glitch: true,
        }
    }
}

/// Which glyph an ascending cell or wake trail should display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DissolveGlyph {
    /// Keep the original source glyph.
    Original,
    /// Index into the caller's Matrix glyph palette (`0..glyph_count`).
    Matrix(usize),
    /// Index into [`FADE_GLYPHS`] (`0..4`).
    Evaporate(usize),
}

/// One wake trail cell trailing below an ascending particle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailCell {
    /// Positive downward row offset from the particle's rounded row (`1..=trail_length`).
    pub offset_rows: u8,
    /// Opacity/intensity factor in `(0.05, 1.0]`, strictly decreasing with `offset_rows`.
    pub decay: f32,
    /// Glyph choice for this trail cell.
    pub glyph: DissolveGlyph,
}

/// Zero-allocation iterator yielding wake [`TrailCell`]s below an in-flight cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmallTrailIter {
    next_k: u8,
    max_k: u8,
    trail_length: u8,
    cell_seed: u64,
    orig_row: i32,
    cur_row: i32,
    local_p: f32,
    tick: u64,
    glyph_count: usize,
}

impl SmallTrailIter {
    const fn empty() -> Self {
        Self {
            next_k: 1,
            max_k: 0,
            trail_length: 0,
            cell_seed: 0,
            orig_row: 0,
            cur_row: 0,
            local_p: 1.0,
            tick: 0,
            glyph_count: 0,
        }
    }
}

impl Iterator for SmallTrailIter {
    type Item = TrailCell;

    fn next(&mut self) -> Option<Self::Item> {
        while self.next_k <= self.max_k {
            let k = self.next_k;
            self.next_k = self.next_k.saturating_add(1);

            let ty = self.cur_row + i32::from(k);
            if ty > self.orig_row {
                continue;
            }
            let decay = (1.0 - self.local_p) * (0.62 / (f32::from(k) + 0.35));
            if decay <= 0.05 {
                continue;
            }
            let h = mix64(
                self.cell_seed ^ (ty as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ (self.tick >> 1),
            );
            let glyph = if k >= self.trail_length || (h & 3) == 0 || self.glyph_count == 0 {
                DissolveGlyph::Evaporate((usize::from(k) + 1).min(FADE_GLYPHS.len() - 1))
            } else {
                DissolveGlyph::Matrix((h as usize) % self.glyph_count)
            };
            return Some(TrailCell {
                offset_rows: k,
                decay,
                glyph,
            });
        }
        None
    }
}

/// Evaluated state of an in-flight cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InFlightCell {
    /// Continuous upward displacement in rows (`local_p.powf(1.85) * travel`).
    pub lift_rows: f32,
    /// Normalized per-cell flight progress in `(0.0, 1.0)`.
    pub local_p: f32,
    /// Foreground blend factor toward accent tint (`0.0..=tint_strength`).
    pub tint_mix: f32,
    /// Initial phosphor lift-off spark blend toward bright head color.
    pub flash_mix: f32,
    /// Foreground ease-out fade factor toward background (`0.0..=1.0`).
    pub fg_fade: f32,
    /// Background badge fade factor toward underlying background (`0.0..=1.0`).
    pub bg_fade: f32,
    /// Whether original bold weight should still be preserved (`local_p < 0.35`).
    pub keep_bold: bool,
    /// Glyph to draw for this cell.
    pub glyph: DissolveGlyph,
    /// Wake trail iterator below this cell.
    pub trails: SmallTrailIter,
}

/// Evaluation result for a single `(col, row)` cell at progress `t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DissolveCell {
    /// Cell has not lifted off yet; draw unchanged at its origin.
    Unchanged,
    /// Cell is actively lifting and dissolving.
    InFlight(InFlightCell),
    /// Cell has finished evaporating.
    Gone,
}

/// A lifted window sub-rectangle during pixel-space dissolve (`oxin`, `forn`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DissolvePiece {
    /// Source sub-rectangle in window-local pixels `(0..w, 0..h)` to sample from the window texture.
    pub src_rect: RectI32,
    /// Destination rectangle in window-local pixels (lifted upward; may extend above `0` up to `-top_margin_px`).
    pub dst_rect: RectI32,
    /// Remaining opacity of the window texture piece in `0.0..=1.0`.
    pub alpha: f32,
    /// Premultiplied accent tint/spark wash color to blend over this lifted piece.
    pub tint: RgbaF32,
}

/// A pixel-space shimmer or wake-trail quad compatible with `rain::atlas()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DissolveQuad {
    pub rect: RectI32,
    /// Index into `rain::atlas()` (`0..33`), or `None` for the trailing solid cell.
    pub glyph: Option<usize>,
    /// Premultiplied RGBA color.
    pub color: RgbaF32,
}

/// Complete pixel-space dissolve layout for a `w × h` window at progress `t`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DissolveFrame {
    /// Stationary window regions still at their origin (draw in-place, like `Rain::visible_rects`).
    pub unchanged: Vec<RectI32>,
    /// Lifted window texture sub-rectangles (`src_rect` → `dst_rect`).
    pub pieces: Vec<DissolvePiece>,
    /// Shimmer and wake-trail quads using `rain::atlas()` indices (`None` = solid cell),
    /// ordered back-to-front (wake trails first, foreground shimmer/evaporate quads on top).
    pub quads: Vec<DissolveQuad>,
}

/// Precomputed per-column upward Matrix dissolve field.
///
/// # Example
///
/// ```
/// use kine::effects::dissolve::{DissolveCell, DissolveConfig, DissolveField, DISSOLVE_GLYPHS};
///
/// let field = DissolveField::new(80, 24, 0, 42, DissolveConfig::default());
/// assert_eq!(field.eval_cell(0, 0, 1, 0.0, DISSOLVE_GLYPHS.len()), DissolveCell::Unchanged);
/// assert_eq!(field.eval_cell(0, 0, 1, 1.0, DISSOLVE_GLYPHS.len()), DissolveCell::Gone);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct DissolveField {
    cols: u16,
    rows: u16,
    top_margin: u16,
    seed: u64,
    cfg: DissolveConfig,
    delay: Vec<f32>,
    speed: Vec<f32>,
}

impl DissolveField {
    /// Precompute smoothed per-column ribbon delays and speeds for a `cols × rows` region.
    pub fn new(cols: u16, rows: u16, top_margin: u16, seed: u64, cfg: DissolveConfig) -> Self {
        let col_count = usize::from(cols);
        let raw: Vec<f32> = (0..col_count)
            .map(|c| unit64(seed, c as u64, 0, 1))
            .collect();
        let speed: Vec<f32> = (0..col_count)
            .map(|c| 0.85 + unit64(seed, c as u64, 0, 2) * 0.60)
            .collect();
        let delay: Vec<f32> = (0..col_count)
            .map(|c| {
                let l = raw[c.saturating_sub(1)];
                let r = raw[(c + 1).min(col_count.saturating_sub(1))];
                (raw[c] * 0.65 + (l + r) * 0.175) * 0.28
            })
            .collect();

        Self {
            cols,
            rows,
            top_margin,
            seed,
            cfg,
            delay,
            speed,
        }
    }

    /// Construct a [`DissolveField`] sized for a `w × h` pixel window divided into
    /// `cell_w × cell_h` cells (e.g. `rain::CELL_W × rain::CELL_H`), with `top_margin_px`
    /// pixels of headroom above the window where lifted pieces remain visible.
    pub fn for_pixels(
        w: i32,
        h: i32,
        top_margin_px: i32,
        cell_w: i32,
        cell_h: i32,
        seed: u64,
        cfg: DissolveConfig,
    ) -> Self {
        let cw = cell_w.max(1);
        let ch = cell_h.max(1);
        let cols = if w <= 0 {
            0
        } else {
            (w / cw).clamp(1, i32::from(u16::MAX)) as u16
        };
        let rows = if h <= 0 {
            0
        } else {
            (h / ch).clamp(1, i32::from(u16::MAX)) as u16
        };
        let top_margin = (top_margin_px.max(0) / ch).min(i32::from(u16::MAX)) as u16;
        Self::new(cols, rows, top_margin, seed, cfg)
    }

    /// Lay out a pixel-space [`DissolveFrame`] for a `w × h` window at progress `t`
    /// (`0.0` = intact window, `1.0` = gone; pass [`crate::clock::Timeline::t_out`]
    /// so opening plays cleanly in reverse).
    ///
    /// Uses the same leftover-sharing cell grid as [`crate::effects::rain::Rain::visible_rects`]
    /// and atlas glyph indices (`0..33`) directly compatible with `rain::atlas()` / `rain::atlas_box()`.
    pub fn pixel_frame(
        &self,
        w: i32,
        h: i32,
        cell_w: i32,
        cell_h: i32,
        t: f32,
        tint: RgbF32,
    ) -> DissolveFrame {
        let mut frame = DissolveFrame::default();
        if w <= 0 || h <= 0 || self.cols == 0 || self.rows == 0 || !t.is_finite() {
            return frame;
        }
        let t = t.clamp(0.0, 1.0);
        if t >= 1.0 {
            return frame;
        }

        let cols = i32::from(self.cols);
        let rows = i32::from(self.rows);
        let ch = cell_h.max(1);
        let _cw = cell_w.max(1);
        let min_y = -(i32::from(self.top_margin) * ch);
        let (gw, gh) = (GLYPH_W * GLYPH_SCALE, GLYPH_H * GLYPH_SCALE);
        let head_rgb = lerp_f32(tint, [1.0, 1.0, 1.0], 0.45);
        const EVAP_ALPHA: [f32; 4] = [0.75, 0.50, 0.28, 0.18];

        let mut fg_quads = Vec::new();
        let mut trail_quads = Vec::new();

        for c in 0..cols {
            let (x0, x1) = (edge(c, cols, w), edge(c + 1, cols, w));
            let cell_w_px = x1 - x0;
            let mut run_start: Option<i32> = None;

            for r in 0..rows {
                let eval = self.eval_cell(c as u16, r as u16, 1, t, BITMAP_GLYPH_COUNT);
                if matches!(eval, DissolveCell::Unchanged) {
                    if run_start.is_none() {
                        run_start = Some(r);
                    }
                    continue;
                }
                if let Some(rs) = run_start.take() {
                    let (y0, y1) = (edge(rs, rows, h), edge(r, rows, h));
                    frame
                        .unchanged
                        .push(RectI32::new(x0, y0, cell_w_px, y1 - y0));
                }

                let DissolveCell::InFlight(cell) = eval else {
                    continue;
                };
                let (y0, y1) = (edge(r, rows, h), edge(r + 1, rows, h));
                let cell_h_px = y1 - y0;
                let src_rect = RectI32::new(x0, y0, cell_w_px, cell_h_px);
                let lift_px = (cell.lift_rows * ch as f32).round() as i32;
                let dst_y = y0 - lift_px;
                let dst_rect = RectI32::new(x0, dst_y, cell_w_px, cell_h_px);

                let piece_alpha = (1.0 - cell.fg_fade).clamp(0.0, 1.0);
                let wash_rgb = lerp_f32(tint, head_rgb, cell.flash_mix);

                if dst_y + cell_h_px > min_y && dst_y < h && piece_alpha > 0.02 {
                    match cell.glyph {
                        DissolveGlyph::Original => {
                            frame.pieces.push(DissolvePiece {
                                src_rect,
                                dst_rect,
                                alpha: piece_alpha,
                                tint: premultiply(wash_rgb, cell.tint_mix * piece_alpha),
                            });
                        }
                        DissolveGlyph::Matrix(idx) => {
                            frame.pieces.push(DissolvePiece {
                                src_rect,
                                dst_rect,
                                alpha: piece_alpha * 0.45,
                                tint: premultiply(wash_rgb, cell.tint_mix * piece_alpha * 0.45),
                            });
                            let quad_rect = centered_glyph_rect(dst_rect, gw, gh);
                            let glyph = (dst_rect.w >= gw && dst_rect.h >= gh).then_some(idx);
                            fg_quads.push(DissolveQuad {
                                rect: quad_rect,
                                glyph,
                                color: premultiply(wash_rgb, piece_alpha),
                            });
                        }
                        DissolveGlyph::Evaporate(stage) => {
                            let st = stage.min(EVAP_ALPHA.len() - 1);
                            let alpha = piece_alpha * EVAP_ALPHA[st];
                            let (rect, glyph) = if st >= 3 && dst_rect.w >= gw && dst_rect.h >= gh {
                                (centered_glyph_rect(dst_rect, gw, gh), Some(DOT_GLYPH_INDEX))
                            } else {
                                (dst_rect, None)
                            };
                            fg_quads.push(DissolveQuad {
                                rect,
                                glyph,
                                color: premultiply(wash_rgb, alpha),
                            });
                        }
                    }
                }

                for trail in cell.trails {
                    let ty = dst_y + i32::from(trail.offset_rows) * ch;
                    if ty + cell_h_px <= min_y || ty >= h {
                        continue;
                    }
                    let tr_cell = RectI32::new(x0, ty, cell_w_px, cell_h_px);
                    let (rect, glyph) = match trail.glyph {
                        DissolveGlyph::Matrix(idx) if tr_cell.w >= gw && tr_cell.h >= gh => {
                            (centered_glyph_rect(tr_cell, gw, gh), Some(idx))
                        }
                        DissolveGlyph::Evaporate(st)
                            if st >= 3 && tr_cell.w >= gw && tr_cell.h >= gh =>
                        {
                            (centered_glyph_rect(tr_cell, gw, gh), Some(DOT_GLYPH_INDEX))
                        }
                        _ => (tr_cell, None),
                    };
                    trail_quads.push(DissolveQuad {
                        rect,
                        glyph,
                        color: premultiply(tint, trail.decay),
                    });
                }
            }

            if let Some(rs) = run_start {
                let (y0, y1) = (edge(rs, rows, h), edge(rows, rows, h));
                frame
                    .unchanged
                    .push(RectI32::new(x0, y0, cell_w_px, y1 - y0));
            }
        }

        trail_quads.extend(fg_quads);
        frame.quads = trail_quads;
        frame
    }

    /// Grid width in columns.
    #[inline]
    pub const fn cols(&self) -> u16 {
        self.cols
    }

    /// Grid height in rows.
    #[inline]
    pub const fn rows(&self) -> u16 {
        self.rows
    }

    /// Active dissolve configuration.
    #[inline]
    pub const fn config(&self) -> DissolveConfig {
        self.cfg
    }

    /// Evaluate cell `(col, row)` with display width `cell_width` (`1` or `2`) at progress `t` in `0.0..=1.0`.
    pub fn eval_cell(
        &self,
        col: u16,
        row: u16,
        cell_width: u8,
        t: f32,
        glyph_count: usize,
    ) -> DissolveCell {
        if !t.is_finite() {
            return DissolveCell::Gone;
        }
        let t = t.clamp(0.0, 1.0);
        if self.cols == 0 || self.rows == 0 || col >= self.cols || row >= self.rows || t >= 1.0 {
            return DissolveCell::Gone;
        }
        if t <= 0.0001 {
            return DissolveCell::Unchanged;
        }

        let (c, r) = (u64::from(col), u64::from(row));
        let rows_f = f32::from(self.rows.max(1));
        let top = f32::from(self.top_margin);

        let jitter = unit64(self.seed, c, r, 3) * 0.08;
        let start = (self.delay[usize::from(col)] + (f32::from(row) / rows_f) * 0.14 + jitter)
            .clamp(0.0, 0.44);
        if t <= start {
            return DissolveCell::Unchanged;
        }

        let remaining = (0.98 - start).max(0.32);
        let life = (remaining * (0.78 + unit64(self.seed, c, r, 4) * 0.22)).min(remaining);
        let local_p = ((t - start) / life).clamp(0.0, 1.0);
        if local_p >= 1.0 {
            return DissolveCell::Gone;
        }

        let travel = ((top + f32::from(row) + 5.0) * 0.70).max(8.0) * self.speed[usize::from(col)];
        let lift_rows = local_p.powf(1.85) * travel;
        let tick = (t * 18.0) as u64;
        let cell_seed = mix64(self.seed ^ (c << 32) ^ (r << 8) ^ 5);

        let tint_strength = self.cfg.tint_strength.clamp(0.0, 1.0);
        let tint_mix = (local_p * 2.4).min(1.0) * tint_strength;
        let flash_mix = if local_p < 0.18 && tint_strength > 0.0 {
            (1.0 - local_p / 0.18) * 0.45 * tint_strength
        } else {
            0.0
        };
        let fade = ((local_p - 0.10) / 0.90).clamp(0.0, 1.0);
        let fg_fade = 1.0 - (1.0 - fade).powi(2);
        let bg_fade = (local_p * 1.35).clamp(0.0, 1.0);
        let keep_bold = local_p < 0.35;

        let glyph = choose_glyph(
            self.cfg.glitch,
            cell_width,
            cell_seed,
            local_p,
            tick,
            glyph_count,
        );

        let trails = if self.cfg.trail_length > 0 && lift_rows >= 0.65 {
            let cur_row = (f32::from(row) - lift_rows).round() as i32;
            let max_k = (lift_rows.floor().min(255.0) as u8).min(self.cfg.trail_length);
            SmallTrailIter {
                next_k: 1,
                max_k,
                trail_length: self.cfg.trail_length,
                cell_seed,
                orig_row: i32::from(row),
                cur_row,
                local_p,
                tick,
                glyph_count,
            }
        } else {
            SmallTrailIter::empty()
        };

        DissolveCell::InFlight(InFlightCell {
            lift_rows,
            local_p,
            tint_mix,
            flash_mix,
            fg_fade,
            bg_fade,
            keep_bold,
            glyph,
            trails,
        })
    }
}

fn choose_glyph(
    glitch: bool,
    cell_width: u8,
    cell_seed: u64,
    local_p: f32,
    tick: u64,
    glyph_count: usize,
) -> DissolveGlyph {
    if !glitch {
        return DissolveGlyph::Original;
    }
    let h = mix64(cell_seed ^ tick.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    if local_p > 0.74 {
        let i = (((local_p - 0.74) / 0.26) * FADE_GLYPHS.len() as f32).floor() as usize;
        return DissolveGlyph::Evaporate(i.min(FADE_GLYPHS.len() - 1));
    }
    if glyph_count == 0 {
        return DissolveGlyph::Original;
    }
    if cell_width == 2 && local_p > 0.22 {
        return DissolveGlyph::Matrix((h as usize) % glyph_count);
    }
    let chance = ((local_p - 0.08) * 1.15).clamp(0.0, 0.85);
    let roll = ((h >> 16) & 0xffff) as f32 / 65535.0;
    if roll < chance {
        DissolveGlyph::Matrix((h as usize) % glyph_count)
    } else {
        DissolveGlyph::Original
    }
}

#[inline]
fn centered_glyph_rect(cell: RectI32, gw: i32, gh: i32) -> RectI32 {
    if cell.w >= gw && cell.h >= gh {
        RectI32::new(
            cell.x + (cell.w - gw) / 2,
            cell.y + (cell.h - gh) / 2,
            gw,
            gh,
        )
    } else {
        cell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_at_zero_and_gone_at_one() {
        let field = DissolveField::new(40, 12, 2, 42, DissolveConfig::default());
        for row in 0..12 {
            for col in 0..40 {
                assert_eq!(
                    field.eval_cell(col, row, 1, 0.0, DISSOLVE_GLYPHS.len()),
                    DissolveCell::Unchanged
                );
                assert_eq!(
                    field.eval_cell(col, row, 1, 1.0, DISSOLVE_GLYPHS.len()),
                    DissolveCell::Gone
                );
            }
        }
        assert_eq!(
            field.eval_cell(0, 0, 1, f32::NAN, DISSOLVE_GLYPHS.len()),
            DissolveCell::Gone
        );
    }

    #[test]
    fn midway_has_in_flight_shimmer_evaporate_and_decreasing_trails() {
        let field = DissolveField::new(40, 16, 0, 7, DissolveConfig::default());
        let mut in_flight = 0usize;
        let mut matrix_glyphs = 0usize;
        let mut evaporate_glyphs = 0usize;
        let mut trails_checked = 0usize;

        for step in [0.45f32, 0.65, 0.82] {
            for row in 0..16 {
                for col in 0..40 {
                    if let DissolveCell::InFlight(cell) =
                        field.eval_cell(col, row, 1, step, DISSOLVE_GLYPHS.len())
                    {
                        in_flight += 1;
                        assert!(cell.lift_rows >= 0.0 && cell.lift_rows.is_finite());
                        match cell.glyph {
                            DissolveGlyph::Matrix(idx) => {
                                assert!(idx < DISSOLVE_GLYPHS.len());
                                matrix_glyphs += 1;
                            }
                            DissolveGlyph::Evaporate(idx) => {
                                assert!(idx < FADE_GLYPHS.len());
                                evaporate_glyphs += 1;
                            }
                            DissolveGlyph::Original => {}
                        }
                        let mut prev_decay = f32::INFINITY;
                        for tr in cell.trails {
                            assert!(tr.decay > 0.05 && tr.decay < prev_decay);
                            prev_decay = tr.decay;
                            trails_checked += 1;
                        }
                    }
                }
            }
        }

        assert!(in_flight > 0);
        assert!(matrix_glyphs > 0);
        assert!(evaporate_glyphs > 0);
        assert!(trails_checked > 0);
    }

    #[test]
    fn schedule_is_deterministic_and_respects_no_glitch() {
        let a = DissolveField::new(20, 10, 0, 99, DissolveConfig::default());
        let b = DissolveField::new(20, 10, 0, 99, DissolveConfig::default());
        for row in 0..10 {
            for col in 0..20 {
                assert_eq!(
                    a.eval_cell(col, row, 1, 0.45, DISSOLVE_GLYPHS.len()),
                    b.eval_cell(col, row, 1, 0.45, DISSOLVE_GLYPHS.len())
                );
            }
        }

        let no_glitch = DissolveField::new(
            20,
            10,
            0,
            99,
            DissolveConfig {
                glitch: false,
                trail_length: 0,
                ..Default::default()
            },
        );
        for row in 0..10 {
            for col in 0..20 {
                if let DissolveCell::InFlight(cell) =
                    no_glitch.eval_cell(col, row, 2, 0.5, DISSOLVE_GLYPHS.len())
                {
                    assert_eq!(cell.glyph, DissolveGlyph::Original);
                    assert_eq!(cell.trails.count(), 0);
                }
            }
        }
    }

    #[test]
    fn pixel_frame_endpoints_bounds_and_atlas_indices() {
        use crate::effects::rain::{CELL_H, CELL_W};

        let tint = [0.0, 1.0, 0.4];
        for (w, h) in [(800, 500), (643, 487), (5, 5)] {
            let field =
                DissolveField::for_pixels(w, h, 0, CELL_W, CELL_H, 42, DissolveConfig::default());

            let f0 = field.pixel_frame(w, h, CELL_W, CELL_H, 0.0, tint);
            let area0: i64 = f0
                .unchanged
                .iter()
                .map(|r| i64::from(r.w) * i64::from(r.h))
                .sum();
            assert_eq!(area0, i64::from(w) * i64::from(h), "{w}x{h} at t=0");
            assert!(f0.pieces.is_empty());
            assert!(f0.quads.is_empty());

            let f1 = field.pixel_frame(w, h, CELL_W, CELL_H, 1.0, tint);
            assert!(f1.unchanged.is_empty() && f1.pieces.is_empty() && f1.quads.is_empty());

            let fnan = field.pixel_frame(w, h, CELL_W, CELL_H, f32::NAN, tint);
            assert!(fnan.unchanged.is_empty() && fnan.pieces.is_empty() && fnan.quads.is_empty());
        }

        let field =
            DissolveField::for_pixels(800, 500, 180, CELL_W, CELL_H, 7, DissolveConfig::default());
        let mid = field.pixel_frame(800, 500, CELL_W, CELL_H, 0.45, tint);
        assert!(!mid.pieces.is_empty(), "expected lifted window pieces");
        assert!(!mid.quads.is_empty(), "expected shimmer/trail quads");

        for p in &mid.pieces {
            assert!(
                p.src_rect.x >= 0
                    && p.src_rect.y >= 0
                    && p.src_rect.x + p.src_rect.w <= 800
                    && p.src_rect.y + p.src_rect.h <= 500
            );
            assert!(p.dst_rect.y <= p.src_rect.y, "pieces lift upward");
            assert!((0.0..=1.0).contains(&p.alpha));
        }
        for q in &mid.quads {
            if let Some(g) = q.glyph {
                assert!(g < BITMAP_GLYPH_COUNT, "atlas index out of range: {g}");
            }
            for ch in q.color {
                assert!((0.0..=1.0).contains(&ch) && ch.is_finite());
            }
        }
    }
}
