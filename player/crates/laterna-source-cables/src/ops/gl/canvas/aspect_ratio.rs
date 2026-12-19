//! Ops.Gl.AspectRatio (old op, in exports only): letterboxes the viewport to an aspect ratio and
//! sets a 45° (radians, as cables passes it) perspective for the children.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;

const ASPECT_RATIOS: [(&str, f64); 10] = [
    ("1:2", 1.0 / 2.0), ("1", 1.0), ("5:4", 5.0 / 4.0), ("4:3", 4.0 / 3.0), ("3:2", 3.0 / 2.0), ("11:8", 11.0 / 8.0),
    ("16:9", 16.0 / 9.0), ("2:1", 2.0), ("21:9", 21.0 / 9.0), ("custom", 0.0),
];

struct AspectRatio {
    trigger: PortId,
    out_w: PortId,
    out_h: PortId,
    ratio: PortId,
    custom: PortId,
    use_vp: PortId,
    tex_w: PortId,
    tex_h: PortId,
    aspect: f64,
}

pub fn aspect_ratio(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let mut op = AspectRatio {
        trigger: b.out_trigger("trigger"),
        out_w: b.out_number("Width"),
        out_h: b.out_number("Height"),
        ratio: b.in_string("Aspect Ratio", "1:2"),
        custom: b.in_float("Custom", 1.777777),
        use_vp: b.in_bool("use viewport size", true),
        tex_w: b.in_float("texture width", 512.0),
        tex_h: b.in_float("texture height", 512.0),
        aspect: 1.0,
    };
    op.update_ratio(b.e);
    Box::new(op)
}

impl AspectRatio {
    fn update_ratio(&mut self, e: &Engine) {
        let sel = e.get(self.ratio).as_str();
        if sel == "custom" {
            self.aspect = e.num(self.custom).abs();
        } else if let Some((_, v)) = ASPECT_RATIOS.iter().find(|(t, _)| *t == sel) {
            self.aspect = *v;
        }
    }
}

impl Op for AspectRatio {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.ratio || p == self.custom {
            self.update_ratio(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let (mut cw, mut ch) = (e.cgl.width as f64, e.cgl.height as f64);
        if !e.bool(self.use_vp) {
            cw = e.num(self.tex_w);
            ch = e.num(self.tex_h);
        }
        let h = self.aspect;
        let (mut w, mut vh) = (ch * h, ch);
        let (mut x, mut y) = (0.0, 0.0);
        if w > cw {
            w = cw;
            vh = cw / h;
        }
        if w < cw {
            x = (cw - w) / 2.0;
        }
        if vh < ch {
            y = (ch - vh) / 2.0;
        }
        let (w, vh, x, y) = (w.ceil(), vh.ceil(), x.ceil(), y.ceil());
        e.set_num(self.out_w, w);
        e.set_num(self.out_h, vh);
        e.cgl.push_viewport(x as i32, y as i32, w as i32, vh as i32);
        e.cgl.set_projection(glm::perspective(45.0, h, 0.1, 1100.0));
        e.trigger(self.trigger);
        e.cgl.pop_viewport();
    }
}
