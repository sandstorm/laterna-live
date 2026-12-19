//! Ops.Color.ColorPalettes

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::round_half_up;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use super::hex_digits::{parse_hex, substring};
use super::palettes::PALETTES;

/// The op builds a 5x8 canvas texture with one column per colour on the next frame
/// (cgl.addNextFrameOnceCallback, which cables runs in renderStart before the main trigger);
/// here it is built before the frame's animation callbacks (Op::before_frame).
struct ColorPalettes {
    index: PortId,
    texture: PortId,
    linear: PortId,
    arr: PortId,
    last_filter: Option<Filter>,
    /// ctx.fillStyle survives between builds; invalid colours ("rgb(NaN,...)") don't replace it
    fill: [u8; 3],
    /// buildTextureLater() was called
    pending: bool,
}

pub fn color_palettes(b: &mut Builder) -> Box<dyn Op> {
    let op = ColorPalettes { index: b.in_float("Index", 0.0), texture: b.out_texture("Texture"), linear: b.in_bool("Smooth", false), arr: b.out_array("Color Array"), last_filter: None, fill: [0, 0, 0], pending: true };
    b.before_frame();
    Box::new(op)
}

impl ColorPalettes {
    fn build(&mut self, e: &mut Engine) {
        let ind = round_half_up(e.num(self.index)) * 5.0;
        let ind = if ind.is_nan() || ind >= (PALETTES.len() - 5) as f64 || ind < 0.0 { 0 } else { ind as usize };
        let (w, h) = (5usize, 8usize);
        let mut arr = vec![0.0; 15];
        let mut cols = [[0u8; 3]; 5];
        for i in 0..5 {
            let c = PALETTES[ind + i];
            let hex = if c.starts_with('#') { substring(c, 1, 7) } else { c };
            let rgb = [parse_hex(substring(hex, 0, 2)), parse_hex(substring(hex, 2, 4)), parse_hex(substring(hex, 4, 6))];
            for k in 0..3 {
                arr[i * 3 + k] = rgb[k] / 255.0;
            }
            if rgb.iter().all(|v| !v.is_nan()) {
                self.fill = rgb.map(|v| v as u8);
            }
            cols[i] = self.fill;
        }
        let mut rgba = Vec::with_capacity(w * h * 4);
        for _ in 0..h {
            for c in cols {
                rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        let filter = if e.bool(self.linear) { Filter::Linear } else { Filter::Nearest };
        match e.texture(self.texture) {
            // initTexture on the existing texture: same object, so no change event downstream
            Some(t) if self.last_filter == Some(filter) => t.upload(&rgba),
            _ => {
                let t = Texture::new(&e.cgl.gl, w as i32, h as i32, filter, Wrap::ClampToEdge, PixelFormat::Rgba8, Some(&rgba));
                e.set_texture(self.texture, Some(t));
            }
        }
        e.set(self.arr, Value::None);
        e.set(self.arr, Value::Arr(Rc::new(arr)));
        self.last_filter = Some(filter);
    }
}

impl Op for ColorPalettes {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.pending = true;
    }
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if self.pending {
            self.pending = false;
            self.build(e);
        }
    }
}
