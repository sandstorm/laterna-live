use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn identity_view_matrix(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), OT("trigger")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            c.e.cgl.push_view_matrix();
            c.e.cgl.set_view(glm::identity());
            c.trig(1);
            c.e.cgl.pop_view_matrix();
        }
    })
}
