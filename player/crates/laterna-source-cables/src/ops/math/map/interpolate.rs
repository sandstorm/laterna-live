use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn interpolate(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value 1", 0.0), F("Value 2", 0.0), F("Percentage", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let r = (c.n(1) - c.n(0)) * c.n(2) + c.n(0);
            c.set(3, r);
        }
    })
}
