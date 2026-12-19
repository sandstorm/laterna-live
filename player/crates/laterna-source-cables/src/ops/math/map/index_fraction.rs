use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn index_fraction(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.5), F("Index", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let (val, idx) = (c.n(0), c.n(1));
            let r = if idx < val.floor() { 1.0 } else if idx > val.ceil() { 0.0 } else { val - val.floor() };
            c.set(2, r);
        }
    })
}
