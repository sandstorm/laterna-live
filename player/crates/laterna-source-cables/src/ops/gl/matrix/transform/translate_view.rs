use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn translate_view(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), F("x", 0.0), F("y", 0.0), F("z", 0.0), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = [c.n(1) as f32, c.n(2) as f32, c.n(3) as f32];
            c.e.cgl.push_view_matrix();
            let m = glm::translate(&c.e.cgl.v_matrix, v);
            c.e.cgl.set_view(m);
            c.trig(4);
            c.e.cgl.pop_view_matrix();
        }
    })
}
