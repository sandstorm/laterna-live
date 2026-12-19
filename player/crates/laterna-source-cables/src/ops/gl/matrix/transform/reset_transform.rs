use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn reset_transform(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("exe"), OT("trigger"), B("Reset Model Transform", true), B("Reset View Transform", true), B("Default View", true)];
    func(b, &ports, false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let (model, view) = (c.b(2), c.b(3));
        if view {
            c.e.cgl.push_view_matrix();
            let mut v = glm::identity();
            if c.b(4) {
                v = glm::translate(&v, [0.0, 0.0, -2.0]);
            }
            c.e.cgl.set_view(v);
        }
        if model {
            c.e.cgl.push_model_matrix();
            c.e.cgl.set_model(glm::identity());
        }
        c.trig(1);
        if view {
            c.e.cgl.pop_view_matrix();
        }
        if model {
            c.e.cgl.pop_model_matrix();
        }
    })
}
