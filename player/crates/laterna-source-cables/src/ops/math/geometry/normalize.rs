use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::js_math::normalize32;

pub fn normalize(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Z", 0.0), ON("Result X", 0.0), ON("Result Y", 0.0), ON("Result Z", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let v = normalize32([c.n(0), c.n(1), c.n(2)]);
            for k in 0..3 {
                c.set(3 + k, v[k]);
            }
        }
    })
}
