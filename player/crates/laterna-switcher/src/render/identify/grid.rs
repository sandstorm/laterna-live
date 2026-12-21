//! The grid over an ME's whole picture, for lining up displays that each show a section of it: squares with their column
//! and row, circles (round when the section has the display's proportions), the diagonals, and the picture's very edge.

use laterna_base_media::pixelfont::text;

const WHITE: [u8; 4] = [255; 4];
const LINE: [u8; 4] = [150, 150, 150, 255];
const LABEL: [u8; 4] = [255, 220, 60, 255];
const DARK: [[u8; 4]; 2] = [[14, 18, 44, 255], [30, 40, 78, 255]];

/// The side of a square: about 16 along the longer side, a multiple of 10 where there is room.
fn cell(w: usize, h: usize) -> usize {
    let side = w.max(h) / 16;
    if side >= 20 { side / 10 * 10 } else { side.max(8) }
}

/// Its pixels, rows from the bottom up as GL has them.
pub(super) fn grid(w: usize, h: usize) -> Vec<u8> {
    let (cell, thin) = (cell(w, h), (w.max(h) / 1000).max(1));
    let (centre_x, centre_y) = (w as f64 / 2.0, h as f64 / 2.0);
    let ring = w.min(h) as f64 / 4.0;
    let colour = |x: usize, y: usize| {
        let near = |distance: f64| distance.abs() < thin as f64;
        let (dx, dy) = (x as f64 + 0.5 - centre_x, y as f64 + 0.5 - centre_y);
        if x < 2 * thin || y < 2 * thin || x + 2 * thin >= w || y + 2 * thin >= h || near(dx) || near(dy) {
            return WHITE;
        }
        let radius = dx.hypot(dy);
        let diagonals = (dx * h as f64 - dy * w as f64, dx * h as f64 + dy * w as f64);
        let across = (w as f64).hypot(h as f64);
        if near(radius - (radius / ring).round().max(1.0) * ring) || near(diagonals.0 / across) || near(diagonals.1 / across) {
            return LINE;
        }
        if x % cell < thin || y % cell < thin { LINE } else { DARK[(x / cell + y / cell) % 2] }
    };
    let mut px: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| colour(x, y))).collect();
    if cell < 30 {
        // (no room for the numbers)
        return upwards(&px, w);
    }
    // (counted from 1, left to right and top to bottom)
    for (row, y) in (0..h.saturating_sub(cell / 2)).step_by(cell).enumerate() {
        for (column, x) in (0..w.saturating_sub(cell / 2)).step_by(cell).enumerate() {
            text(&mut px, w, &format!("{}.{}", column + 1, row + 1), x + cell / 8, y + cell / 8, (cell * 3 / 4).min(w - x), cell / 3, LABEL);
        }
    }
    upwards(&px, w)
}

/// The rows from the bottom up.
fn upwards(px: &[u8], w: usize) -> Vec<u8> {
    px.chunks(w * 4).rev().flatten().copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_edge_is_the_pictures() {
        for (w, h) in [(16, 16), (768, 256), (1080, 3840)] {
            let px = grid(w, h);
            assert_eq!(px.len(), w * h * 4);
            let at = |x: usize, y: usize| &px[(y * w + x) * 4..][..4];
            assert_eq!([at(0, h / 3), at(w - 1, h / 3), at(w / 3, 0), at(w / 3, h - 1), at(w / 2, 0)], [&WHITE; 5], "{w}x{h}");
        }
        assert_eq!((cell(3840, 1080), cell(768, 256), cell(96, 32)), (240, 40, 8));
    }

    /// LATERNA_PICTURE=<file.png> cargo test grid_png -- --ignored
    #[test]
    #[ignore]
    fn grid_png() {
        let (w, h) = (2880usize, 1080usize);
        let down: Vec<u8> = grid(w, h).chunks(w * 4).rev().flatten().copied().collect();
        std::fs::write(std::env::var("LATERNA_PICTURE").unwrap(), laterna_base_media::png::encode_rgba(w as u32, h as u32, &down)).unwrap();
    }
}
