use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn identity(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            c.e.cgl.push_model_matrix();
            c.e.cgl.set_model(glm::identity());
            c.trig(1);
            c.e.cgl.pop_model_matrix();
        }
    })
}
