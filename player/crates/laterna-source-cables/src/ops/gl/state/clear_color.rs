//! Ops.Gl.ClearColor

use crate::engine::{Builder, Engine, Op, PortId};

pub(crate) struct ClearColor {
    pub(crate) trigger: PortId,
    pub(crate) depth: PortId,
    pub(crate) rgba: [PortId; 4],
}

pub fn clear_color(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(ClearColor {
        trigger: b.out_trigger("trigger"),
        depth: b.in_bool("Clear Depth", true),
        rgba: [b.in_float("r", 0.1), b.in_float("g", 0.1), b.in_float("b", 0.1), b.in_float("a", 1.0)],
    })
}

impl Op for ClearColor {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let c = self.rgba.map(|p| e.num(p) as f32);
        e.cgl.clear(c[0], c[1], c[2], c[3], e.bool(self.depth));
        e.trigger(self.trigger);
    }
}
