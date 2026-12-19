use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn round_even_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), S("Mode", "Ceil"), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let n = c.n(0) / 2.0;
            let r = 2.0 * if c.s(1) == "Floor" { n.floor() } else { n.ceil() };
            c.set(2, r);
        }
    })
}
