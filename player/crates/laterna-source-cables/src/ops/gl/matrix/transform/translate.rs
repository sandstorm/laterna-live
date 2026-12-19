//! Ops.Gl.Matrix.Translate

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;

struct Translate {
    trigger: PortId,
    xyz: [PortId; 3],
}

pub fn translate(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Translate {
        trigger: b.out_trigger("trigger"),
        xyz: [b.in_float("x", 0.0), b.in_float("y", 0.0), b.in_float("z", 0.0)],
    })
}

impl Op for Translate {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let v = self.xyz.map(|p| e.num(p) as f32);
        e.cgl.push_model_matrix();
        e.cgl.m_matrix = glm::translate(&e.cgl.m_matrix, v);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}
