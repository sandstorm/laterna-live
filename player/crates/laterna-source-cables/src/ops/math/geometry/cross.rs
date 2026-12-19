use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::js_math::r32;

pub fn cross(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Exec"), F("X1", 0.0), F("Y1", 0.0), F("Z1", 0.0), F("X2", 0.0), F("Y2", 0.0), F("Z2", 0.0), OT("Next"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let a = [1, 2, 3].map(|i| r32(c.n(i)));
            let v = [4, 5, 6].map(|i| r32(c.n(i)));
            let r = [a[1] * v[2] - a[2] * v[1], a[2] * v[0] - a[0] * v[2], a[0] * v[1] - a[1] * v[0]].map(r32);
            for k in 0..3 {
                c.set(8 + k, r[k]);
            }
            c.trig(7);
        }
    })
}
