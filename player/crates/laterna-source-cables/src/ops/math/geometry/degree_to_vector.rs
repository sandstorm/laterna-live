use crate::engine::{Builder, Op};
use crate::glm::DEG2RAD;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn degree_to_vector(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("degree", 0.0), ON("x", 0.0), ON("y", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let rad = c.n(0) * DEG2RAD;
            c.set(1, -1.0 * rad.sin());
            c.set(2, rad.cos());
        }
    })
}
