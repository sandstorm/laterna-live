use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn number_divisible(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), F("Divisor", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = c.n(0) % c.n(1) == 0.0;
            c.set_bool(2, r);
        }
    })
}
