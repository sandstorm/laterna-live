use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::matrix_values::transform_mat4;

pub fn coordinates(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), OT("trigger"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let p = transform_mat4([0.0; 3], &c.e.cgl.m_matrix);
            for k in 0..3 {
                c.set(2 + k, p[k]);
            }
            c.trig(1);
        }
    })
}
