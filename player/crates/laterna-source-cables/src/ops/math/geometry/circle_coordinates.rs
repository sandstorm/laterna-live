use crate::engine::{Builder, Op};
use crate::glm::DEG2RAD;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn circle_coordinates(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Position", 0.0), F("Radius", 1.0), F("Offset", 0.0), F("Speed", 1.0), ON("X", 0.0), ON("Y", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let r = c.n(1);
            let a = (360.0 * (c.n(0) * c.n(3) + c.n(2))) * DEG2RAD;
            c.set(4, a.sin() * r);
            c.set(5, a.cos() * r);
        }
    })
}
