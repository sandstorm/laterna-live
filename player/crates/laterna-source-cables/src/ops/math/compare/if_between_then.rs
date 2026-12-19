use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn if_between_then(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("exe"), F("number", 0.0), F("min", 0.0), F("max", 1.0), OT("then"), OT("else"), ON("bs between", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let n = c.n(1);
            let between = n >= c.n(2) && n < c.n(3);
            c.set_bool(6, between);
            c.trig(if between { 4 } else { 5 });
        }
    })
}
