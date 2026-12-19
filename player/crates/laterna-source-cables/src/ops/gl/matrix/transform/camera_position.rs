use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn camera_position(b: &mut Builder) -> Box<dyn Op> {
    let mut inv = glm::identity();
    func(b, &[T("render"), OT("trigger"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, move |c, ev| {
        if ev == Ev::Trigger(0) {
            if let Some(m) = glm::invert(&c.e.cgl.v_matrix) {
                inv = m;
            }
            for k in 0..3 {
                c.set(2 + k, inv[12 + k] as f64);
            }
            c.trig(1);
        }
    })
}
