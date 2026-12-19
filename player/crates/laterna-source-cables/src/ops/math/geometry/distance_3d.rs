use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn distance_3d_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Calc"), F("x1", 0.0), F("y1", 0.0), F("z1", 0.0), F("x2", 0.0), F("y2", 0.0), F("z2", 0.0), OT("Next"), ON("distance", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let (xd, yd, zd) = (c.n(4) - c.n(1), c.n(5) - c.n(2), c.n(6) - c.n(3));
            c.set(8, (xd * xd + yd * yd + zd * zd).sqrt());
            c.trig(7);
        }
    })
}
