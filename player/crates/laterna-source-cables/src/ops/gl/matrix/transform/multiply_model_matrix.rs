use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::matrix_values::{identity_value, mat_of};

pub fn multiply_model_matrix(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), B("Identity", false), OT("trigger"), A("matrix")], true, |c, ev| match ev {
        Ev::Init => c.setv(3, identity_value()),
        Ev::Trigger(0) => {
            c.e.cgl.push_model_matrix();
            if c.b(1) {
                c.e.cgl.set_model(glm::identity());
            }
            if let Some(m) = mat_of(c, 3) {
                c.e.cgl.transform_model(&m);
            }
            c.trig(2);
            c.e.cgl.pop_model_matrix();
        }
        _ => {}
    })
}
