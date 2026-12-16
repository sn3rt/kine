//! Unified Matrix Rain effect with exact `oxin` and `krax` parity, plus
//! optional 5×7 hand-drawn RGBA bitmap atlas (`feature = "atlas"`).

use std::f32::consts::TAU;
use std::ops::Range;
use std::time::Instant;

use crate::clock::{Dir, Easing, Timeline};
use crate::color::{lerp_f32, premultiply, RgbF32, RgbaF32};
use crate::hash::{hash32, unit32};
use crate::spring::RectI32;

/// Half-width katakana, digits, and punctuation used by TUI Matrix rain (`krax`).
pub const RAIN_GLYPHS: [char; 60] = [
    'ｱ', 'ｲ', 'ｳ', 'ｴ', 'ｵ', 'ｶ', 'ｷ', 'ｸ', 'ｹ', 'ｺ', 'ｻ', 'ｼ', 'ｽ', 'ｾ', 'ｿ', 'ﾀ', 'ﾁ', 'ﾂ', 'ﾃ',
    'ﾄ', 'ﾅ', 'ﾆ', 'ﾇ', 'ﾈ', 'ﾉ', 'ﾊ', 'ﾋ', 'ﾌ', 'ﾍ', 'ﾎ', 'ﾏ', 'ﾐ', 'ﾑ', 'ﾒ', 'ﾓ', 'ﾔ', 'ﾕ', 'ﾖ',
    'ﾗ', 'ﾘ', 'ﾙ', 'ﾚ', 'ﾛ', 'ﾜ', 'ﾝ', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ':', '.',
    '+', '*', '=',
];

/// Default logical cell width in pixels (`oxin`).
pub const CELL_W: i32 = 12;
/// Default logical cell height in pixels (`oxin`).
pub const CELL_H: i32 = 18;
/// Hand-drawn bitmap glyph width in pixels.
pub const GLYPH_W: i32 = 5;
/// Hand-drawn bitmap glyph height in pixels.
pub const GLYPH_H: i32 = 7;
/// Default integer upscale factor for bitmap glyphs in pixel quads.
pub const GLYPH_SCALE: i32 = 2;

/// Milliseconds between flicker ticks.
pub const FLICKER_MS: u32 = 95;
/// One in this many cells flickers over time.
pub const FLICKER_ONE_IN: u32 = 16;

/// Number of hand-drawn 5×7 glyphs in the bitmap atlas.
const BITMAP_GLYPH_COUNT: usize = 33;

/// Number of hand-drawn 5×7 glyphs exposed by [`atlas`] and [`atlas_box`].
#[cfg(feature = "atlas")]
pub const ATLAS_GLYPH_COUNT: usize = BITMAP_GLYPH_COUNT;

/// Glyphs sit side by side in the atlas with a 1px transparent gap; followed by one solid cell.
#[cfg(feature = "atlas")]
const ATLAS_STRIDE: i32 = GLYPH_W + 1;
#[cfg(feature = "atlas")]
const SOLID_INDEX: usize = ATLAS_GLYPH_COUNT;

/// 33 hand-drawn 5×7 glyph bitmaps verbatim from `oxin/src/rain.rs` (leftmost pixel in bit 4).
#[cfg(feature = "atlas")]
#[rustfmt::skip]
const BITMAP_GLYPHS: [[u8; 7]; ATLAS_GLYPH_COUNT] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110], // 0
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110], // 1
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111], // 2
    [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110], // 3
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010], // 4
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110], // 5
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110], // 6
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000], // 7
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110], // 8
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100], // 9
    [0b11111, 0b00001, 0b00110, 0b00100, 0b00100, 0b01000, 0b10000], // a
    [0b00001, 0b00010, 0b00100, 0b01100, 0b10100, 0b00100, 0b00100], // i
    [0b00100, 0b11111, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000], // u
    [0b00000, 0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111], // e
    [0b00010, 0b11111, 0b00010, 0b00110, 0b01010, 0b10010, 0b00010], // o
    [0b01000, 0b11111, 0b01001, 0b01001, 0b01001, 0b10001, 0b10010], // ka
    [0b00100, 0b11111, 0b00100, 0b11111, 0b00100, 0b00100, 0b00100], // ki
    [0b01000, 0b01111, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000], // ku
    [0b01000, 0b01111, 0b10010, 0b00010, 0b00010, 0b00100, 0b01000], // ke
    [0b00000, 0b11111, 0b00001, 0b00001, 0b00001, 0b00001, 0b11111], // ko
    [0b01010, 0b11111, 0b01010, 0b01010, 0b00010, 0b00100, 0b01000], // sa
    [0b11000, 0b00001, 0b11001, 0b00001, 0b00010, 0b00100, 0b11000], // shi
    [0b10101, 0b10101, 0b10101, 0b00001, 0b00010, 0b00100, 0b01000], // tsu
    [0b01110, 0b00000, 0b11111, 0b00100, 0b00100, 0b00100, 0b01000], // te
    [0b00100, 0b11111, 0b00100, 0b00100, 0b00100, 0b01000, 0b10000], // na
    [0b00000, 0b01010, 0b01010, 0b10001, 0b10001, 0b10001, 0b00000], // ha
    [0b11100, 0b00011, 0b11100, 0b00011, 0b00000, 0b11100, 0b00011], // mi
    [0b10001, 0b10001, 0b10001, 0b10001, 0b00001, 0b00010, 0b00100], // ri
    [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000], // :
    [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100], // .
    [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000], // +
    [0b00000, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00000], // *
    [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000], // =
];

/// Snapshot of a Matrix Rain animation at a single instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rain {
    /// `true` when uncovering/opening, `false` when wiping/closing.
    pub showing: bool,
    /// Eased progress in `0.0..=1.0`.
    pub p: f32,
    /// Per-run deterministic seed.
    pub seed: u32,
    /// Elapsed milliseconds since animation start, for glyph flicker.
    pub elapsed_ms: u32,
}

/// Glyph drawn at a trail cell when not gapped out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RainGlyph {
    /// Index into the caller's glyph palette (`0..glyph_count`).
    pub glyph_idx: usize,
    /// Interpolation weight from white (`0.0`) toward column color (`1.0`); `0.55` at head, `1.0` otherwise.
    pub head_mix: f32,
    /// Glyph opacity in `0.15..=1.0`.
    pub alpha: f32,
    /// `true` for the leading bright head cell (`depth == 0`).
    pub is_head: bool,
}

/// One active cell in a rain column trail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RainCell {
    pub row: i32,
    /// Distance behind the head (`0` = head).
    pub depth: i32,
    /// Index into the caller's color palette.
    pub color_idx: usize,
    /// Background wash tint opacity (`0.45 * left` when `showing && depth > 0`, else `0.0`).
    pub tint_alpha: f32,
    /// `None` on the 1-in-4 gap cells.
    pub glyph: Option<RainGlyph>,
}

/// A pixel-space quad to draw over a window (`glyph: None` is a solid tint quad).
///
/// `color` is premultiplied RGBA.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RainQuad {
    pub rect: RectI32,
    pub glyph: Option<usize>,
    pub color: RgbaF32,
}

#[derive(Clone, Copy, Debug)]
struct Column {
    delay: f32,
    speed: f32,
    trail: i32,
    color_idx: usize,
}

#[inline]
fn grid_dims(w: i32, h: i32, cell_w: i32, cell_h: i32) -> (i32, i32) {
    ((w / cell_w.max(1)).max(1), (h / cell_h.max(1)).max(1))
}

#[inline]
fn edge(i: i32, n: i32, size: i32) -> i32 {
    (i64::from(i) * i64::from(size) / i64::from(n)) as i32
}

impl Rain {
    /// Evaluate a [`Rain`] snapshot from a [`Timeline`] using `EaseOutQuad`
    /// when opening (`Dir::In`) and `EaseInOutQuad` when closing (`Dir::Out`).
    pub fn from_timeline(timeline: &Timeline, now: Instant) -> Self {
        let showing = timeline.dir == Dir::In;
        let easing = if showing {
            Easing::EaseOutQuad
        } else {
            Easing::EaseInOutQuad
        };
        Self {
            showing,
            p: timeline.eased(now, easing) as f32,
            seed: timeline.seed32(),
            elapsed_ms: timeline.elapsed_ms(now),
        }
    }

    fn column(&self, i: i32, colors: usize) -> Column {
        let phase = unit32(self.seed, -1, 0) * TAU;
        let wave = 0.08 * (0.5 + 0.5 * (i as f32 * 0.45 + phase).sin());
        let jitter = unit32(self.seed, i, 0) * 0.16;
        Column {
            delay: (jitter + wave + 0.06).clamp(0.0, 0.3),
            speed: 1.0 + unit32(self.seed, i, 1) * 0.38,
            trail: 6 + (unit32(self.seed, i, 2) * 8.0) as i32,
            color_idx: ((unit32(self.seed, i, 3) * colors as f32) as usize).min(colors.max(1) - 1),
        }
    }

    fn head(&self, c: &Column, rows: i32) -> i32 {
        let p = if self.p.is_finite() {
            self.p.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let q = ((p - c.delay) / (1.0 - c.delay) * c.speed).clamp(0.0, 1.0);
        (q * (rows + c.trail + 1) as f32).floor() as i32 - 1
    }

    fn glyph_index(&self, col: i32, row: i32, glyph_count: usize) -> usize {
        let at = hash32(self.seed ^ hash32(((col as u32) << 16) ^ row as u32));
        let tick = if at.is_multiple_of(FLICKER_ONE_IN) {
            self.elapsed_ms / FLICKER_MS
        } else {
            0
        };
        (hash32(at ^ tick.wrapping_mul(0x9e37_79b9)) as usize) % glyph_count.max(1)
    }

    /// Row range of column `col` that shows underlying content:
    /// `0..head` when opening, `(head + 1)..rows` when closing.
    pub fn visible_rows(&self, col: i32, rows: i32) -> Range<i32> {
        if rows <= 0 {
            return 0..0;
        }
        let head = self.head(&self.column(col, 1), rows);
        if self.showing {
            0..head.clamp(0, rows)
        } else {
            (head + 1).clamp(0, rows)..rows
        }
    }

    /// Active trail cells for column `col` in a `rows`-tall grid (head first, then trail).
    pub fn trail_cells(
        &self,
        col: i32,
        rows: i32,
        color_count: usize,
        glyph_count: usize,
    ) -> Vec<RainCell> {
        if rows <= 0 {
            return Vec::new();
        }
        let c = self.column(col, color_count.max(1));
        let head = self.head(&c, rows);
        let mut out = Vec::new();

        for d in 0..=c.trail {
            let row = head - d;
            if row < 0 {
                break;
            }
            if row >= rows {
                continue;
            }
            let left = 1.0 - d as f32 / (c.trail + 1) as f32;
            let tint_alpha = if self.showing && d > 0 {
                0.45 * left
            } else {
                0.0
            };
            let gap =
                d > 0 && hash32(self.seed ^ hash32((col * 7919 + row) as u32)).is_multiple_of(4);
            let glyph = if gap || glyph_count == 0 {
                None
            } else {
                let (head_mix, alpha, is_head) = match d {
                    0 => (0.55, 1.0, true),
                    1 | 2 => (1.0, 1.0, false),
                    _ => (1.0, (left * 1.15).clamp(0.15, 1.0), false),
                };
                Some(RainGlyph {
                    glyph_idx: self.glyph_index(col, row, glyph_count),
                    head_mix,
                    alpha,
                    is_head,
                })
            };

            out.push(RainCell {
                row,
                depth: d,
                color_idx: c.color_idx,
                tint_alpha,
                glyph,
            });
        }

        out
    }

    /// Visible content rectangles in a `w × h` pixel box using `oxin`'s exact
    /// leftover-sharing `edge` division.
    pub fn visible_rects(&self, w: i32, h: i32, cell_w: i32, cell_h: i32) -> Vec<RectI32> {
        if w <= 0 || h <= 0 {
            return Vec::new();
        }
        let (cols, rows) = grid_dims(w, h, cell_w, cell_h);
        let mut out = Vec::new();
        for i in 0..cols {
            let (x0, x1) = (edge(i, cols, w), edge(i + 1, cols, w));
            let range = self.visible_rows(i, rows);
            if range.start < range.end {
                let (y0, y1) = (edge(range.start, rows, h), edge(range.end, rows, h));
                out.push(RectI32::new(x0, y0, x1 - x0, y1 - y0));
            }
        }
        out
    }

    /// Pixel-space quads drawn over a `w × h` window: tints first (opening only),
    /// then centered 5×7 bitmap glyphs, all with premultiplied RGBA colors.
    pub fn pixel_quads(
        &self,
        w: i32,
        h: i32,
        cell_w: i32,
        cell_h: i32,
        colors: &[RgbF32],
    ) -> Vec<RainQuad> {
        if w <= 0 || h <= 0 {
            return Vec::new();
        }
        let (cols, rows) = grid_dims(w, h, cell_w, cell_h);
        let fallback = [[1.0f32, 1.0, 1.0]];
        let palette = if colors.is_empty() {
            &fallback[..]
        } else {
            colors
        };
        let (gw, gh) = (GLYPH_W * GLYPH_SCALE, GLYPH_H * GLYPH_SCALE);
        let (mut tints, mut glyphs) = (Vec::new(), Vec::new());

        for i in 0..cols {
            let (x0, x1) = (edge(i, cols, w), edge(i + 1, cols, w));
            for cell in self.trail_cells(i, rows, palette.len(), BITMAP_GLYPH_COUNT) {
                let (y0, y1) = (edge(cell.row, rows, h), edge(cell.row + 1, rows, h));
                let rect = RectI32::new(x0, y0, x1 - x0, y1 - y0);
                let col_rgb = palette[cell.color_idx];

                if cell.tint_alpha > 0.0 {
                    tints.push(RainQuad {
                        rect,
                        glyph: None,
                        color: premultiply(col_rgb, cell.tint_alpha),
                    });
                }

                if let Some(g) = cell.glyph {
                    if rect.w < gw || rect.h < gh {
                        continue;
                    }
                    let rgb = if g.is_head {
                        lerp_f32([1.0, 1.0, 1.0], col_rgb, g.head_mix)
                    } else {
                        col_rgb
                    };
                    glyphs.push(RainQuad {
                        rect: RectI32::new(
                            rect.x + (rect.w - gw) / 2,
                            rect.y + (rect.h - gh) / 2,
                            gw,
                            gh,
                        ),
                        glyph: Some(g.glyph_idx),
                        color: premultiply(rgb, g.alpha),
                    });
                }
            }
        }

        tints.extend(glyphs);
        tints
    }
}

/// Build the RGBA8 bitmap atlas (`width, height, pixels`): white glyphs in the
/// alpha channel, 1px transparent gap between glyphs, and one trailing solid
/// cell at index [`ATLAS_GLYPH_COUNT`] (`33`).
#[cfg(feature = "atlas")]
pub fn atlas() -> (i32, i32, Vec<u8>) {
    let w = ATLAS_STRIDE * (ATLAS_GLYPH_COUNT as i32 + 1);
    let h = GLYPH_H;
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let solid = [0b11111u8; 7];

    for (g, bitmap) in BITMAP_GLYPHS
        .iter()
        .chain(std::iter::once(&solid))
        .enumerate()
    {
        for (y, bits) in bitmap.iter().enumerate() {
            for x in 0..GLYPH_W {
                if bits & (1 << (GLYPH_W - 1 - x)) != 0 {
                    let at = ((y as i32 * w + g as i32 * ATLAS_STRIDE + x) * 4) as usize;
                    pixels[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
    }

    (w, h, pixels)
}

/// Normalized UV rectangle `(x, y, width, height)` inside [`atlas`] for `glyph`
/// (`None` selects the trailing solid cell).
#[cfg(feature = "atlas")]
pub fn atlas_box(glyph: Option<usize>) -> (f32, f32, f32, f32) {
    let w = (ATLAS_STRIDE * (ATLAS_GLYPH_COUNT as i32 + 1)) as f32;
    let g = glyph.unwrap_or(SOLID_INDEX).min(SOLID_INDEX) as i32;
    let x = (g * ATLAS_STRIDE) as f32;
    (x / w, 0.0, GLYPH_W as f32 / w, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::time::Duration;

    const GREEN: [RgbF32; 1] = [[0.0, 1.0, 0.0]];

    fn rain(showing: bool, p: f32) -> Rain {
        Rain {
            showing,
            p,
            seed: 7,
            elapsed_ms: 0,
        }
    }

    fn area(rects: &[RectI32]) -> i64 {
        rects.iter().map(|r| i64::from(r.w) * i64::from(r.h)).sum()
    }

    #[test]
    fn opening_and_closing_endpoints_and_alignment() {
        let (w, h) = (800, 500);
        assert!(rain(true, 0.0)
            .visible_rects(w, h, CELL_W, CELL_H)
            .is_empty());
        assert!(rain(true, 0.0)
            .pixel_quads(w, h, CELL_W, CELL_H, &GREEN)
            .is_empty());
        assert_eq!(
            area(&rain(true, 1.0).visible_rects(w, h, CELL_W, CELL_H)),
            i64::from(w * h)
        );
        assert!(rain(true, 1.0)
            .pixel_quads(w, h, CELL_W, CELL_H, &GREEN)
            .is_empty());

        assert_eq!(
            area(&rain(false, 0.0).visible_rects(w, h, CELL_W, CELL_H)),
            i64::from(w * h)
        );
        assert!(rain(false, 0.0)
            .pixel_quads(w, h, CELL_W, CELL_H, &GREEN)
            .is_empty());
        assert!(rain(false, 1.0)
            .visible_rects(w, h, CELL_W, CELL_H)
            .is_empty());
        assert!(rain(false, 1.0)
            .pixel_quads(w, h, CELL_W, CELL_H, &GREEN)
            .is_empty());

        for r in rain(true, 0.5).visible_rects(w, h, CELL_W, CELL_H) {
            assert_eq!(r.y, 0);
        }
        for r in rain(false, 0.5).visible_rects(w, h, CELL_W, CELL_H) {
            assert_eq!(r.y + r.h, h);
        }
    }

    #[test]
    fn monotonic_reveal_and_bounds_on_odd_and_tiny_sizes() {
        let (w, h) = (640, 480);
        let (mut prev_open, mut prev_close) = (0i64, i64::from(w * h));
        for step in 0..=40 {
            let p = step as f32 / 40.0;
            let o = area(&rain(true, p).visible_rects(w, h, CELL_W, CELL_H));
            let c = area(&rain(false, p).visible_rects(w, h, CELL_W, CELL_H));
            assert!(o >= prev_open);
            assert!(c <= prev_close);
            prev_open = o;
            prev_close = c;
        }

        let (ow, oh) = (643, 487);
        for step in 0..=20 {
            let r = rain(step % 2 == 0, step as f32 / 20.0);
            for b in r.visible_rects(ow, oh, CELL_W, CELL_H).into_iter().chain(
                r.pixel_quads(ow, oh, CELL_W, CELL_H, &GREEN)
                    .into_iter()
                    .map(|q| q.rect),
            ) {
                assert!(
                    b.x >= 0 && b.y >= 0 && b.x + b.w <= ow && b.y + b.h <= oh,
                    "{b:?}"
                );
            }
        }

        assert_eq!(
            area(&rain(true, 1.0).visible_rects(5, 5, CELL_W, CELL_H)),
            25
        );
        assert!(rain(true, 1.0)
            .pixel_quads(5, 5, CELL_W, CELL_H, &GREEN)
            .is_empty());
    }

    #[test]
    fn determinism_staggering_colors_and_flicker() {
        let a = rain(true, 0.4).visible_rects(800, 500, CELL_W, CELL_H);
        assert_eq!(a, rain(true, 0.4).visible_rects(800, 500, CELL_W, CELL_H));
        let heights: HashSet<i32> = a.iter().map(|r| r.h).collect();
        assert!(heights.len() > 3);

        let other = Rain {
            seed: 8,
            ..rain(true, 0.4)
        };
        assert_ne!(a, other.visible_rects(800, 500, CELL_W, CELL_H));

        let colors = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let quads = rain(true, 0.5).pixel_quads(800, 500, CELL_W, CELL_H, &colors);
        let used: HashSet<[u8; 3]> = quads
            .iter()
            .filter(|q| q.glyph.is_none())
            .map(|q| {
                [
                    (q.color[0] > 0.0) as u8,
                    (q.color[1] > 0.0) as u8,
                    (q.color[2] > 0.0) as u8,
                ]
            })
            .collect();
        assert_eq!(used.len(), 2);

        // Flicker rate over 1000ms: some change, < 25% change.
        let r0 = rain(false, 0.5);
        let r1 = Rain {
            elapsed_ms: 1000,
            ..r0
        };
        let mut total = 0usize;
        let mut changed = 0usize;
        for col in 0..40 {
            let c0 = r0.trail_cells(col, 24, 1, RAIN_GLYPHS.len());
            let c1 = r1.trail_cells(col, 24, 1, RAIN_GLYPHS.len());
            for (x, y) in c0.iter().zip(c1.iter()) {
                if let (Some(gx), Some(gy)) = (x.glyph, y.glyph) {
                    total += 1;
                    if gx.glyph_idx != gy.glyph_idx {
                        changed += 1;
                    }
                }
            }
        }
        assert!(changed > 0 && changed * 4 < total, "{changed}/{total}");
    }

    #[test]
    fn from_timeline_uses_expected_curves() {
        let t0 = Instant::now();
        let tl_in = Timeline::with_seed(Dir::In, 400, 3, t0);
        let tl_out = Timeline::with_seed(Dir::Out, 400, 3, t0);
        let r_in = Rain::from_timeline(&tl_in, t0 + Duration::from_millis(100));
        let r_out = Rain::from_timeline(&tl_out, t0 + Duration::from_millis(100));
        assert!(r_in.showing && r_in.p > 0.25);
        assert!(!r_out.showing && r_out.p < 0.25);
        assert_eq!(r_out.elapsed_ms, 100);

        let nan_rain = Rain {
            p: f32::NAN,
            ..r_out
        };
        assert!(nan_rain.visible_rows(0, 12).is_empty());
    }

    #[cfg(feature = "atlas")]
    #[test]
    fn atlas_has_all_glyphs_gaps_and_solid_cell() {
        let (w, h, pixels) = atlas();
        assert_eq!(w, (GLYPH_W + 1) * (ATLAS_GLYPH_COUNT as i32 + 1));
        assert_eq!(h, GLYPH_H);
        assert_eq!(pixels.len(), (w * h * 4) as usize);

        let (x, y, bw, bh) = atlas_box(None);
        let px = ((x * w as f32) as i32 + 2) * 4 + 3 * w * 4;
        assert_eq!(pixels[px as usize + 3], 255);
        assert_eq!((y, bh), (0.0, 1.0));
        assert!((bw * w as f32 - GLYPH_W as f32).abs() < 1e-4);

        for g in 0..ATLAS_GLYPH_COUNT as i32 {
            let gap = (g * ATLAS_STRIDE + GLYPH_W) * 4 + 3;
            assert_eq!(pixels[gap as usize], 0, "gap after glyph {g}");
        }
    }
}
