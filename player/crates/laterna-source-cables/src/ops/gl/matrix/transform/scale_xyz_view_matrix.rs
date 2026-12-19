use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn scale_xyz_view_matrix(b: &mut Builder) -> Box<dyn Op> {
    let mut m = glm::identity();
    func(b, &[T("render"), F("x", 1.0), F("y", 1.0), F("z", 1.0), OT("trigger")], true, move |c, ev| match ev {
        Ev::Init | Ev::Change(1..=3) => m = glm::scale(&glm::identity(), [c.n(1) as f32, c.n(2) as f32, c.n(3) as f32]),
        Ev::Trigger(0) => {
            c.e.cgl.push_view_matrix();
            let v = glm::multiply(&c.e.cgl.v_matrix, &m);
            c.e.cgl.set_view(v);
            c.trig(4);
            c.e.cgl.pop_view_matrix();
        }
        _ => {}
    })
}
