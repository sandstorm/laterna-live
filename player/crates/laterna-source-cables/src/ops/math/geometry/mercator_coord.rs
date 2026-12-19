use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::js_math::PI;

pub fn mercator_coord(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Latitude", 0.0), F("Longitude", 0.0), F("MapWidth", 1.0), ON("X", 0.0), ON("Y", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let w = c.n(2);
            let x = (c.n(1) + 180.0) * (w / 360.0);
            let lat = c.n(0) * PI / 180.0;
            let merc = (PI / 4.0 + lat / 2.0).tan().ln();
            let y = 0.5 - w * merc / (2.0 * PI);
            c.set(3, x);
            c.set(4, 0.0 - y);
        }
    })
}
