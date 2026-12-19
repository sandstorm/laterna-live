//! =============================================================================================
//! Ops.Gl.Textures.ColorTexture

use crate::engine::{Builder, Engine, Op, OpId, PortId};
use crate::ops::gl::framebuffer::Framebuffer2;
use crate::texture::{Filter, PixelFormat, Wrap};

struct ColorTexture {
    op: OpId,
    rgba: [PortId; 4],
    out: PortId,
    fb: Option<Framebuffer2>,
    was_fp: bool,
}

pub fn color_texture(b: &mut Builder) -> Box<dyn Op> {
    let mut rgba = [0; 4];
    for (i, name) in ["r", "g", "b"].iter().enumerate() {
        let v = b.random();
        rgba[i] = b.in_float(name, v);
    }
    rgba[3] = b.in_float("a", 1.0);
    let out = b.out_texture("texture_out");
    b.e.add_next_frame_once(b.op);
    Box::new(ColorTexture { op: b.op, rgba, out, fb: None, was_fp: false })
}

impl Op for ColorTexture {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.add_next_frame_once(self.op);
    }
    fn frame_once(&mut self, e: &mut Engine) {
        let [r, g, b, a] = self.rgba.map(|p| e.num(p));
        let out_of_range = |x: f64| !(0.0..=1.0).contains(&x);
        let fp = self.was_fp || out_of_range(r) || out_of_range(g) || out_of_range(b);
        if self.fb.is_none() || self.was_fp != fp {
            let format = if fp { PixelFormat::Rgba32F } else { PixelFormat::Rgba8 };
            self.fb = Some(Framebuffer2::new(&e.cgl.gl, 8, 8, format, 0, Filter::Linear, Wrap::Repeat, false, true));
            self.was_fp = fp;
        }
        let fb = self.fb.as_ref().unwrap();
        fb.render_start(e);
        e.cgl.clear(r as f32, g as f32, b as f32, a as f32, false);
        fb.render_end(e);
        let tex = fb.color.clone();
        e.set_texture(self.out, Some(tex));
    }
}
