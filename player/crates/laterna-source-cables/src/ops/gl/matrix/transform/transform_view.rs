//! Ops.Graphics.TransformView / Ops.Gl.Matrix.TransformView

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm::DEG2RAD;
use crate::glm;

struct TransformView {
    pos: [PortId; 3],
    scale: PortId,
    rot: [PortId; 3],
    trigger: PortId,
}

pub fn transform_view(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let pos = [b.in_float("posX", 0.0), b.in_float("posY", 0.0), b.in_float("posZ", 0.0)];
    // inFloat("scale") is 0, then scale.set(1.0) in the constructor
    let scale = b.in_float("scale", 1.0);
    let rot = [b.in_float("rotX", 0.0), b.in_float("rotY", 0.0), b.in_float("rotZ", 0.0)];
    Box::new(TransformView { pos, scale, rot, trigger: b.out_trigger("trigger") })
}

impl Op for TransformView {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // The ops' dirty flags never reset (the reset assigns to the handler names), so the
        // matrix is rebuilt on every frame from the current values.
        let pos = self.pos.map(|p| e.num(p));
        let mut m = glm::identity();
        if pos != [0.0; 3] {
            m = glm::translate(&m, pos.map(|x| x as f32));
        }
        let r = self.rot.map(|p| e.num(p));
        if r[0] != 0.0 {
            m = glm::rotate_x(&m, r[0] * DEG2RAD);
        }
        if r[1] != 0.0 {
            m = glm::rotate_y(&m, r[1] * DEG2RAD);
        }
        if r[2] != 0.0 {
            m = glm::rotate_z(&m, r[2] * DEG2RAD);
        }
        let s = e.num(self.scale);
        if s != 0.0 {
            m = glm::scale(&m, [s as f32; 3]);
        }
        e.cgl.push_view_matrix();
        let v = glm::multiply(&e.cgl.v_matrix, &m);
        e.cgl.set_view(v);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
    }
}
