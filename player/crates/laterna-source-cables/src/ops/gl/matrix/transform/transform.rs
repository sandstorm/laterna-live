//! Ops.Graphics.Transform

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;
use crate::glm;

struct Transform {
    pos: [PortId; 3],
    scale: PortId,
    rot: [PortId; 3],
    trigger: PortId,
    matrix: glm::Mat4,
    dirty: bool,
}

pub fn transform(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(Transform {
        pos: [b.in_float("posX", 0.0), b.in_float("posY", 0.0), b.in_float("posZ", 0.0)],
        scale: b.in_float("scale", 1.0),
        rot: [b.in_float("rotX", 0.0), b.in_float("rotY", 0.0), b.in_float("rotZ", 0.0)],
        trigger: b.out_trigger("trigger"),
        matrix: glm::identity(),
        dirty: true,
    })
}

impl Op for Transform {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.dirty = true;
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if self.dirty {
            let pos = self.pos.map(|p| e.num(p) as f32);
            let mut m = glm::identity();
            if pos != [0.0; 3] {
                m = glm::translate(&m, pos);
            }
            let r = self.rot.map(|p| e.num(p));
            if r[0] != 0.0 { m = glm::rotate_x(&m, r[0] * DEG2RAD); }
            if r[1] != 0.0 { m = glm::rotate_y(&m, r[1] * DEG2RAD); }
            if r[2] != 0.0 { m = glm::rotate_z(&m, r[2] * DEG2RAD); }
            let s = e.num(self.scale) as f32;
            m = glm::scale(&m, [s, s, s]);
            self.matrix = m;
            self.dirty = false;
        }
        e.cgl.push_model_matrix();
        e.cgl.transform_model(&self.matrix);
        e.trigger(self.trigger);
        e.cgl.pop_model_matrix();
    }
}
