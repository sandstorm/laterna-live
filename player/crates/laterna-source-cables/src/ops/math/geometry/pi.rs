use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::js_math::PI;

pub fn pi(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Multiply amount", 1.0), ON("Pi", PI)], false, |c, ev| {
        if ev.changed(&[0]) {
            let v = PI * c.n(0);
            c.set(1, v);
        }
    })
}
