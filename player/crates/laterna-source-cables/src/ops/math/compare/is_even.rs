use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::to_int32;

pub fn is_even(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("number1", 0.0), ON("result", 0.0)], true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0]) {
            let r = to_int32(c.n(0)) & 1 == 0;
            c.set_bool(1, r);
        }
    })
}
