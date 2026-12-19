//! Ops.Gl.Perspective

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;

struct Perspective {
    render: PortId,
    axis: PortId,
    fov: PortId,
    near: PortId,
    far: PortId,
    auto_aspect: PortId,
    aspect: PortId,
    trigger: PortId,
    out_aspect: PortId,
    /// 1: "Horizontal" (set on Axis changes only)
    horizontal: bool,
}

pub fn perspective(b: &mut Builder) -> Box<dyn Op> {
    let render = b.in_trigger("render");
    let axis = b.in_string("Axis", "Vertical");
    let fov = b.in_float("fov y", 45.0);
    let near = b.in_float("frustum near", 0.1);
    let far = b.in_float("frustum far", 20.0);
    let auto_aspect = b.in_bool("Auto Aspect Ratio", true);
    let aspect = b.in_float("Aspect Ratio", 0.0);
    let trigger = b.out_trigger("trigger");
    let out_aspect = b.out_number("Aspect");
    Box::new(Perspective { render, axis, fov, near, far, auto_aspect, aspect, trigger, out_aspect, horizontal: false })
}

/// perspectiveFovX from the op (f = 2 / fovx, as written there)
fn perspective_fov_x(fovx: f64, aspect: f64, near: f64, far: f64) -> glm::Mat4 {
    let f = 1.0 / fovx * 2.0;
    let mut o = [0.0f64; 16];
    o[0] = f;
    o[5] = f / (1.0 / aspect);
    o[11] = -1.0;
    if far.is_finite() {
        let nf = 1.0 / (near - far);
        o[10] = (far + near) * nf;
        o[14] = 2.0 * far * near * nf;
    } else {
        o[10] = -1.0;
        o[14] = -2.0 * near;
    }
    o.map(|x| x as f32)
}

impl Op for Perspective {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.axis {
            self.horizontal = e.get(self.axis).as_str() == "Horizontal";
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.render {
            return;
        }
        let vp = e.cgl.viewport;
        let asp = if e.bool(self.auto_aspect) { vp[2] as f64 / vp[3] as f64 } else { e.num(self.aspect) };
        e.set_num(self.out_aspect, asp);
        e.cgl.push_p_matrix();
        let (fov, near, far) = (e.num(self.fov) * 0.0174533, e.num(self.near), e.num(self.far));
        e.cgl.p_matrix = if self.horizontal { perspective_fov_x(fov, asp, near, far) } else { glm::perspective(fov, asp, near, far) };
        e.trigger(self.trigger);
        e.cgl.pop_p_matrix();
    }
}
