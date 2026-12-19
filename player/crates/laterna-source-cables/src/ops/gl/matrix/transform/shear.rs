use crate::engine::{Builder, Op};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn shear(b: &mut Builder) -> Box<dyn Op> {
    let mut m = glm::identity();
    func(b, &[T("render"), F("shearX", 0.5), F("shearY", 0.0), OT("trigger")], false, move |c, ev| match ev {
        Ev::Change(1 | 2) => {
            m = glm::identity();
            m[1] = c.n(1).tan() as f32;
            m[4] = c.n(2).tan() as f32;
        }
        Ev::Trigger(0) => {
            c.e.cgl.push_model_matrix();
            c.e.cgl.transform_model(&m);
            c.trig(3);
            c.e.cgl.pop_model_matrix();
        }
        _ => {}
    })
}
