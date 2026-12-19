use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::matrix_values::{identity_value, mat_of};

pub fn multiply_projection_matrix_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), A("matrix"), B("Identity", false), OT("trigger")], true, |c, ev| match ev {
        Ev::Init => c.setv(1, identity_value()),
        Ev::Trigger(0) => {
            c.e.cgl.push_p_matrix();
            if let Some(m) = mat_of(c, 1) {
                let p = if c.b(2) { glm::identity() } else { c.e.cgl.p_matrix };
                c.e.cgl.set_projection(glm::multiply(&p, &m));
            }
            c.trig(3);
            c.e.cgl.pop_p_matrix();
        }
        _ => {}
    })
}
