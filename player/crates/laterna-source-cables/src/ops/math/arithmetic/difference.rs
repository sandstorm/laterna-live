use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn difference(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number A", 0.0), F("Number B", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = (c.n(0) - c.n(1)).abs();
            c.set(2, r);
        }
    })
}
