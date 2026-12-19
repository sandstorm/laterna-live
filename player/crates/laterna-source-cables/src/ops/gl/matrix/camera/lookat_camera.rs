//! Ops.Gl.Matrix.LookatCamera

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;
use super::look_at::look_at;

struct LookatCamera {
    render: PortId,
    trigger: PortId,
    /// eye xyz, center xyz, up xyz
    v: [PortId; 9],
    arr: PortId,
}

pub fn lookat_camera(b: &mut Builder) -> Box<dyn Op> {
    let render = b.in_trigger("render");
    let trigger = b.out_trigger("trigger");
    // inFloat(name) then .set(): eye 5,5,5, center 0, up 0,1,0
    let defaults = [("eyeX", 5.0), ("eyeY", 5.0), ("eyeZ", 5.0), ("centerX", 0.0), ("centerY", 0.0), ("centerZ", 0.0), ("upX", 0.0), ("upY", 1.0), ("upZ", 0.0)];
    let v = defaults.map(|(n, d)| b.in_float(n, d));
    let arr = b.out_array("Array");
    Box::new(LookatCamera { render, trigger, v, arr })
}

impl Op for LookatCamera {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.render {
            return;
        }
        e.cgl.push_view_matrix();
        let vals = self.v.map(|p| e.num(p));
        e.set(self.arr, crate::engine::Value::Arr(std::rc::Rc::new(vals.to_vec())));
        // vec3.set into Float32Arrays
        let f = |i: usize| [vals[i], vals[i + 1], vals[i + 2]].map(|x| x as f32 as f64);
        let look = look_at(f(0), f(3), f(6));
        e.cgl.v_matrix = glm::multiply(&e.cgl.v_matrix, &look);
        e.trigger(self.trigger);
        e.cgl.pop_view_matrix();
    }
}
