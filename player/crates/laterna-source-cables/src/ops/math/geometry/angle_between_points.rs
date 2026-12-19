use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::js_math::PI;

pub fn angle_between_points(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Point 1 X", 0.0), F("Point 1 Y", 0.0), F("Point 2 X", 0.0), F("Point 2 Y", 0.0), ON("Angle", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let theta = (c.n(1) - c.n(3)).atan2(c.n(0) - c.n(2));
            c.set(4, theta * 180.0 / PI * -1.0);
        }
    })
}
