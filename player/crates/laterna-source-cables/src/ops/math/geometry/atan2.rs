use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn atan2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Phase", 0.0), F("Frequency", 1.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = c.n(3) * c.n(0).atan2(c.n(1)) + c.n(2);
            c.set(4, r);
        }
    })
}
