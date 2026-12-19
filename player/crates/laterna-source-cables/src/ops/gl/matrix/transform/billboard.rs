use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn billboard(b: &mut Builder) -> Box<dyn Op> {
    let (mut mm, mut mv) = (glm::identity(), glm::identity());
    func(b, &[T("Exec"), OT("Next")], false, move |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        if let Some(i) = glm::invert(&c.e.cgl.m_matrix) {
            mm = i;
        }
        if let Some(i) = glm::invert(&c.e.cgl.v_matrix) {
            mv = i;
        }
        mm = glm::multiply(&mm, &mv);
        mm[12] = 0.0;
        mm[13] = 0.0;
        mm[14] = 0.0;
        c.e.cgl.push_model_matrix();
        c.e.cgl.push_view_matrix();
        c.e.cgl.transform_model(&mm);
        c.trig(1);
        c.e.cgl.pop_view_matrix();
        c.e.cgl.pop_model_matrix();
    })
}
