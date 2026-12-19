//! A 2D canvas for the TextTexture ops: a premultiplied RGBA bitmap that fills rectangles and draws text
//! as Chrome's canvas does.

use crate::engine::Engine;
use crate::fonts;

/// A canvas bitmap: premultiplied RGBA, row 0 at the top. `Canvas::new` is `canvas.width = w`
/// (transparent black).
pub(super) struct Canvas {
    pub(super) w: usize,
    pub(super) h: usize,
    px: Vec<[f32; 4]>,
}

/// "rgba(" + Math.floor(r * 255) + "," ... + a + ")" as the ops build their fillStyle (straight alpha)
pub(super) fn css_rgba(r: f64, g: f64, b: f64, a: f64) -> [f32; 4] {
    let c = |v: f64| ((v * 255.0).floor().clamp(0.0, 255.0) / 255.0) as f32;
    [c(r), c(g), c(b), a.clamp(0.0, 1.0) as f32]
}

pub(super) const WHITE: [f32; 4] = [1.0; 4];

pub(super) const DEBUG_RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// length of [a0, a1] inside the pixel [p, p + 1]
fn overlap(a0: f32, a1: f32, p: usize) -> f32 {
    (a1.min(p as f32 + 1.0) - a0.max(p as f32)).max(0.0)
}

impl Canvas {
    pub(super) fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[0.0; 4]; w * h] }
    }

    fn composite(&mut self, i: usize, cov: f32, color: [f32; 4]) {
        let a = color[3] * cov;
        let p = &mut self.px[i];
        for k in 0..3 {
            p[k] = color[k] * a + p[k] * (1.0 - a);
        }
        p[3] = a + p[3] * (1.0 - a);
    }

    /// pixel coverage of the axis-aligned rect [x0, x1] x [y0, y1], added into `cov` times `sign`
    fn rect_coverage(&self, x0: f32, y0: f32, x1: f32, y1: f32, cov: &mut [f32], sign: f32) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (px0, py0) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
        let (px1, py1) = ((x1.ceil().max(0.0) as usize).min(self.w), (y1.ceil().max(0.0) as usize).min(self.h));
        for y in py0..py1 {
            let fy = overlap(y0, y1, y);
            for x in px0..px1 {
                cov[y * self.w + x] += sign * fy * overlap(x0, x1, x);
            }
        }
    }

    fn fill_coverage(&mut self, cov: &[f32], color: [f32; 4]) {
        for (i, &c) in cov.iter().enumerate() {
            if c > 0.0 {
                self.composite(i, c.min(1.0), color);
            }
        }
    }

    /// ctx.fillRect (also a stroked horizontal line with butt caps)
    pub(super) fn fill_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: [f32; 4]) {
        let mut cov = vec![0f32; self.w * self.h];
        self.rect_coverage(x0, y0, x1, y1, &mut cov, 1.0);
        self.fill_coverage(&cov, color);
    }

    /// ctx.rect(x, y, w, h) + ctx.stroke() with lineWidth `lw` (miter joins: the outer box is square)
    pub(super) fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, lw: f32, color: [f32; 4]) {
        let hw = lw / 2.0;
        let mut cov = vec![0f32; self.w * self.h];
        self.rect_coverage(x - hw, y - hw, x + w + hw, y + h + hw, &mut cov, 1.0);
        self.rect_coverage(x + hw, y + hw, x + w - hw, y + h - hw, &mut cov, -1.0);
        self.fill_coverage(&cov, color);
    }

    /// ctx.fillText(text, x, y) with textAlign `align`, `y` being the alphabetic baseline
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_text(&mut self, f: &fonts::LoadedFont, size: f32, ls: f32, text: &str, x: f32, y: f32, align: &str, color: [f32; 4]) {
        if size <= 0.0 || text.is_empty() {
            return;
        }
        let width = fonts::measure_spaced(f, size, text, ls);
        let x = match align {
            "center" => x - width / 2.0,
            "right" => x - width,
            _ => x,
        };
        let mut cov = vec![0f32; self.w * self.h];
        fonts::fill_text_spaced(f, size, text, ls, x, y, &mut cov, self.w, self.h);
        self.fill_coverage(&cov, color);
    }

    /// texture data as texImage2D gets it from the canvas: flipped (UNPACK_FLIP_Y), premultiplied
    /// or not (UNPACK_PREMULTIPLY_ALPHA), from the canvas' 8 bit premultiplied store
    pub(super) fn to_rgba(&self, premultiplied: bool) -> Vec<u8> {
        let mut out = vec![0u8; self.w * self.h * 4];
        for y in 0..self.h {
            for x in 0..self.w {
                let p = self.px[(self.h - 1 - y) * self.w + x];
                let a8 = (p[3] * 255.0).round();
                let o = &mut out[(y * self.w + x) * 4..][..4];
                for k in 0..3 {
                    let c8 = (p[k] * 255.0).round().min(a8);
                    o[k] = if premultiplied {
                        c8 as u8
                    } else if a8 > 0.0 {
                        (c8 * 255.0 / a8).round().min(255.0) as u8
                    } else {
                        0
                    };
                }
                o[3] = a8 as u8;
            }
        }
        out
    }
}

/// ctx.font = weight + size + "px " + family, resolved like the canvas font shorthand
pub(super) fn canvas_font(e: &mut Engine, family: &str, weight: &str) -> Option<std::sync::Arc<fonts::LoadedFont>> {
    e.cgl.fonts.get_weight(family, fonts::css_weight(weight))
}
