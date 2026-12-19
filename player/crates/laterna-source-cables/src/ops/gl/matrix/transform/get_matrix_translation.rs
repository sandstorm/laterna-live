use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::matrix_values::{mat_of, transform_mat4};

pub fn get_matrix_translation(b: &mut Builder) -> Box<dyn Op> {
    let mut inv = glm::identity();
    func(b, &[T("render"), A("Matrix"), OT("trigger"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, move |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(m) = mat_of(c, 1) else { return };
        if let Some(i) = glm::invert(&m) {
            inv = i;
        }
        let p = transform_mat4([0.0; 3], &inv);
        for k in 0..3 {
            c.set(3 + k, p[k]);
        }
        c.trig(2);
    })
}
