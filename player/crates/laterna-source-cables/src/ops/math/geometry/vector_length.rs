use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::js_math::r32;

pub fn vector_length(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Z", 0.0), ON("Length", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let [x, y, z] = [0, 1, 2].map(|i| r32(c.n(i)));
            c.set(3, (x * x + y * y + z * z).sqrt());
        }
    })
}
