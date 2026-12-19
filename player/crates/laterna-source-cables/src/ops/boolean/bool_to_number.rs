use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Boolean.BoolToNumber_v2
pub fn bool_to_number_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("Use Value 1", false), F("Value 0", 0.0), F("Value 1", 1.0), ON("Out Value", 0.0)], false, |c, ev| {
        if let Ev::Change(_) = ev {
            let v = if c.b(0) { c.v(2) } else { c.v(1) };
            c.setv(3, v);
        }
    })
}

/// Ops.Boolean.BoolToNumber
pub fn bool_to_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("bool", false), ON("number", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.b(0);
            c.set(1, if v { 1.0 } else { 0.0 });
        }
    })
}
