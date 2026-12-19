use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn distance_2d(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("x1", 0.0), F("y1", 0.0), F("x2", 0.0), F("y2", 0.0), ON("distance", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let (xd, yd) = (c.n(2) - c.n(0), c.n(3) - c.n(1));
            c.set(4, (xd * xd + yd * yd).sqrt());
        }
    })
}
