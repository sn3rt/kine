//! Zero-dependency sub-cell terminal quantization helpers for rendering
//! continuous normalized effects sharply on ANSI cell grids (`krax`, `buff`).

/// Six-level Unicode shade/coverage ramp from empty to solid block.
pub const DENSITY_RAMP: [char; 6] = [' ', '·', '░', '▒', '▓', '█'];

/// Map coverage in `0.0..=1.0` to a [`DENSITY_RAMP`] glyph.
#[inline]
pub fn density_char(coverage: f32) -> char {
    let c = coverage.clamp(0.0, 1.0);
    let idx = (c * (DENSITY_RAMP.len() - 1) as f32).round() as usize;
    DENSITY_RAMP[idx.min(DENSITY_RAMP.len() - 1)]
}

/// Encode two vertical sub-cell pixels into a Unicode half-block glyph.
#[inline]
pub const fn half_block_vertical(top_on: bool, bottom_on: bool) -> char {
    match (top_on, bottom_on) {
        (false, false) => ' ',
        (true, false) => '▀',
        (false, true) => '▄',
        (true, true) => '█',
    }
}

/// Encode two horizontal sub-cell pixels into a Unicode half-block glyph.
#[inline]
pub const fn half_block_horizontal(left_on: bool, right_on: bool) -> char {
    match (left_on, right_on) {
        (false, false) => ' ',
        (true, false) => '▌',
        (false, true) => '▐',
        (true, true) => '█',
    }
}

/// Encode a `2 × 4` sub-cell pixel grid (`dots[row][col]`, rows `0..4`, cols `0..2`)
/// into a Unicode Braille pattern (`U+2800..=U+28FF`).
///
/// Bit layout per Unicode standard:
/// - left column (`col = 0`): rows `0..3` -> bits `0, 1, 2, 6` (`0x01, 0x02, 0x04, 0x40`)
/// - right column (`col = 1`): rows `0..3` -> bits `3, 4, 5, 7` (`0x08, 0x10, 0x20, 0x80`)
#[inline]
pub fn braille_char(dots: [[bool; 2]; 4]) -> char {
    const BITS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
    let mut mask = 0u32;
    for (row, rbits) in dots.iter().zip(BITS.iter()) {
        if row[0] {
            mask |= rbits[0];
        }
        if row[1] {
            mask |= rbits[1];
        }
    }
    char::from_u32(0x2800 + mask).unwrap_or('⠀')
}

/// Normalized cell-center `(u, v)` in `0.0..=1.0` for `(col, row)` inside a `cols × rows` grid.
#[inline]
pub fn cell_uv(col: u16, row: u16, cols: u16, rows: u16) -> (f32, f32) {
    let u = (f32::from(col) + 0.5) / f32::from(cols.max(1));
    let v = (f32::from(row) + 0.5) / f32::from(rows.max(1));
    (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
}

/// Inverse of [`cell_uv`]: map normalized `(u, v)` to a grid cell `(col, row)`,
/// returning `None` if either coordinate is non-finite or falls outside `cols × rows`.
#[inline]
pub fn uv_to_cell(u: f32, v: f32, cols: u16, rows: u16) -> Option<(u16, u16)> {
    if !u.is_finite() || !v.is_finite() || cols == 0 || rows == 0 {
        return None;
    }
    let col = (u * f32::from(cols) - 0.5).round() as i32;
    let row = (v * f32::from(rows) - 0.5).round() as i32;
    if col < 0 || col >= i32::from(cols) || row < 0 || row >= i32::from(rows) {
        return None;
    }
    Some((col as u16, row as u16))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braille_bits_match_unicode_standard() {
        assert_eq!(braille_char([[false; 2]; 4]), '\u{2800}');

        let mut d = [[false; 2]; 4];
        d[0][0] = true;
        assert_eq!(braille_char(d), '\u{2801}');

        let mut d = [[false; 2]; 4];
        d[3][0] = true;
        assert_eq!(braille_char(d), '\u{2840}');

        let mut d = [[false; 2]; 4];
        d[3][1] = true;
        assert_eq!(braille_char(d), '\u{2880}');

        assert_eq!(braille_char([[true; 2]; 4]), '⣿');
    }

    #[test]
    fn density_half_blocks_and_cell_uv() {
        assert_eq!(density_char(0.0), ' ');
        assert_eq!(density_char(1.0), '█');
        assert_eq!(half_block_vertical(true, false), '▀');
        assert_eq!(half_block_vertical(false, true), '▄');
        assert_eq!(half_block_horizontal(true, false), '▌');
        assert_eq!(half_block_horizontal(false, true), '▐');

        let (u, v) = cell_uv(0, 0, 2, 4);
        assert!((u - 0.25).abs() < 1e-6);
        assert!((v - 0.125).abs() < 1e-6);

        for row in 0..4u16 {
            for col in 0..2u16 {
                let (cu, cv) = cell_uv(col, row, 2, 4);
                assert_eq!(uv_to_cell(cu, cv, 2, 4), Some((col, row)));
            }
        }
        assert_eq!(uv_to_cell(f32::NAN, 0.5, 10, 10), None);
        assert_eq!(uv_to_cell(-0.2, 0.5, 10, 10), None);
        assert_eq!(uv_to_cell(1.2, 0.5, 10, 10), None);
        assert_eq!(uv_to_cell(0.5, 0.5, 0, 10), None);
    }
}
