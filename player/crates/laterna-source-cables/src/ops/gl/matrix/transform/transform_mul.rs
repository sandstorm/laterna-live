use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::matrix_values::transform_mat4;

pub fn transform_mul(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), F("mul", 0.0), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let p = transform_mat4([0.0; 3], &c.e.cgl.m_matrix);
            let mul = c.n(1);
            c.e.cgl.push_model_matrix();
            let m = glm::translate(&c.e.cgl.m_matrix, p.map(|x| (x * mul) as f32));
            c.e.cgl.set_model(m);
            c.trig(2);
            c.e.cgl.pop_model_matrix();
        }
    })
}
