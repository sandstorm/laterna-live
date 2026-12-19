//! Ops.Gl.Orthogonal_v2

use crate::engine::{Builder, Engine, Op, PortId};
use crate::glm;

struct OrthogonalV2 {
    bounds: PortId,
    axis: PortId,
    near: PortId,
    far: PortId,
    trigger: PortId,
    ratio: PortId,
    width: PortId,
    height: PortId,
}

pub fn orthogonal_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    Box::new(OrthogonalV2 {
        bounds: b.in_float("bounds", 2.0),
        axis: b.in_string("Axis", "X"),
        near: b.in_float("frustum near", -100.0),
        far: b.in_float("frustum far", 100.0),
        trigger: b.out_trigger("trigger"),
        ratio: b.out_number("Ratio"),
        width: b.out_number("Width"),
        height: b.out_number("Height"),
    })
}

impl Op for OrthogonalV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let vp = e.cgl.viewport;
        let (w, h) = (vp[2] as f64, vp[3] as f64);
        let (bd, near, far) = (e.num(self.bounds), e.num(self.near), e.num(self.far));
        e.cgl.push_p_matrix();
        let (ow, oh, ratio) = match e.get(self.axis).as_str().as_str() {
            "X" => {
                let r = h / w;
                e.cgl.p_matrix = glm::ortho(-bd, bd, -bd * r, bd * r, near, far);
                (bd * 2.0, bd * r * 2.0, r)
            }
            "Y" => {
                let r = w / h;
                e.cgl.p_matrix = glm::ortho(-bd * r, bd * r, -bd, bd, near, far);
                (bd * r * 2.0, bd * 2.0, r)
            }
            _ => {
                e.cgl.p_matrix = glm::ortho(-bd, bd, -bd, bd, near, far);
                (bd * 2.0, bd * 2.0, 1.0)
            }
        };
        e.set_num(self.width, ow);
        e.set_num(self.height, oh);
        e.set_num(self.ratio, ratio);
        e.trigger(self.trigger);
        e.cgl.pop_p_matrix();
    }
}
