//! Ops.Gl.Matrix.Scale

use crate::engine::{Builder, Engine, Op, PortId};

struct Scale {
    s: [PortId; 4],
    trigger: PortId,
}

pub fn scale(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Scale {
        s: [b.in_float("scale", 1.0), b.in_float("x", 1.0), b.in_float("y", 1.0), b.in_float("z", 1.0)],
        trigger: b.out_trigger("trigger"),
    })
}

impl Op for Scale {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let [s, x, y, z] = self.s.map(|p| e.num(p));
        e.cgl.push_model_matrix();
        e.cgl.scale_model([(s * x) as f32, (s * y) as f32, (s * z) as f32]);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}
