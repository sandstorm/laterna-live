use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.String.GateString
pub fn gate_string(b: &mut Builder) -> Box<dyn Op> {
    let ports = [S("String In", "hello"), B("Pass Through", false), S("When False", "keep last string"), S("Custom Value", ""), OS("String Out")];
    func(b, &ports, false, |c, ev| {
        if !matches!(ev, Ev::Change(0..=3)) {
            return;
        }
        if c.b(1) {
            let v = c.v(0);
            c.setv(4, Value::Str("".into()));
            c.setv(4, v);
        } else if c.s(2) == "custom" {
            let v = c.v(3);
            c.setv(4, v);
        }
    })
}
