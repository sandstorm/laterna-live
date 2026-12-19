//! Canvas 2D text: measureText and fillText (textAlign "left", textBaseline "alphabetic") on a coverage buffer.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use super::loaded_font::LoadedFont;

/// Ink extent of `text` (union of the glyph outline boxes) as (above, below) the alphabetic
/// baseline in px: TextMetrics actualBoundingBoxAscent/Descent with textBaseline "alphabetic".
/// (0, 0) when no glyph has an outline.
pub fn ink_extent(f: &LoadedFont, font_size: f32, text: &str) -> (f32, f32) {
    let s = font_size / f.upem;
    let (mut top, mut bottom) = (f32::NEG_INFINITY, f32::INFINITY);
    for c in text.chars() {
        if let Some(o) = f.font.outline(f.font.glyph_id(c)) {
            // ab_glyph keeps the font-unit box with min.y = yMax, max.y = yMin
            top = top.max(o.bounds.min.y);
            bottom = bottom.min(o.bounds.max.y);
        }
    }
    if top == f32::NEG_INFINITY {
        return (0.0, 0.0);
    }
    (top * s, -bottom * s)
}

/// CSS font-size (em) to ab_glyph's scale (ascent - descent height).
pub fn css_px_scale(font: &FontVec, font_size: f32) -> PxScale {
    let upem = font.units_per_em().unwrap_or(1000.0);
    PxScale::from(font_size * font.height_unscaled() / upem)
}

/// ctx.measureText(text).width (ctx.letterSpacing is added after every character)
pub fn measure(font: &FontVec, font_size: f32, text: &str) -> f32 {
    measure_spaced(font, font_size, text, 0.0)
}

pub fn measure_spaced(font: &FontVec, font_size: f32, text: &str, letter_spacing: f32) -> f32 {
    let sf = font.as_scaled(css_px_scale(font, font_size));
    text.chars().map(|c| sf.h_advance(font.glyph_id(c)) + letter_spacing).sum()
}

/// ctx.fillText(text, x, y) onto a single-channel coverage buffer, y being the alphabetic baseline.
pub fn fill_text(font: &FontVec, font_size: f32, text: &str, x: f32, y: f32, buf: &mut [f32], w: usize, h: usize) {
    fill_text_spaced(font, font_size, text, 0.0, x, y, buf, w, h)
}

#[allow(clippy::too_many_arguments)]
pub fn fill_text_spaced(font: &FontVec, font_size: f32, text: &str, letter_spacing: f32, x: f32, y: f32, buf: &mut [f32], w: usize, h: usize) {
    let scale = css_px_scale(font, font_size);
    let sf = font.as_scaled(scale);
    let mut pen = x;
    for c in text.chars() {
        let id = font.glyph_id(c);
        // Chrome on Linux renders canvas text without subpixel positioning: origins snap to pixels
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(pen.round(), y.round()));
        pen += sf.h_advance(id) + letter_spacing;
        if let Some(og) = font.outline_glyph(glyph) {
            let b = og.px_bounds();
            og.draw(|gx, gy, cov| {
                let (px, py) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let i = py as usize * w + px as usize;
                    buf[i] = (buf[i] + cov).min(1.0);
                }
            });
        }
    }
}
