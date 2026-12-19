use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn viewport_size(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), OT("Next"), ON("X", 0.0), ON("Y", 0.0), ON("Width", 0.0), ON("Height", 0.0)], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let vp = c.e.cgl.viewport;
            for k in 0..4 {
                c.set(2 + k, vp[k] as f64);
            }
            c.trig(1);
        }
    })
}
