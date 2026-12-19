use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// reads the model matrix, not the input (as in cables); the input only has to be set
pub fn get_matrix_scaling(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), A("Matrix"), OT("trigger"), ON("Scaling", 0.0)], false, |c, ev| {
        if ev != Ev::Trigger(0) || !c.v(1).truthy() {
            return;
        }
        let m = c.e.cgl.m_matrix.map(|x| x as f64);
        c.set(3, m[8].hypot(m[9]).hypot(m[10]));
        c.trig(2);
    })
}
