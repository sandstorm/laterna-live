use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::parse_float;

/// Ops.String.StringToNumber
pub fn string_to_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", "0"), ON("Number", 0.0), ON("Not a number", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            c.setv(2, Value::Bool(false));
            let v = c.v(0);
            let n = match &v {
                Value::Str(s) => parse_float(s),
                Value::Num(n) => *n,
                _ => f64::NAN,
            };
            if n.is_nan() {
                c.setv(2, Value::Bool(true));
                c.set(1, 0.0);
                return;
            }
            c.set(1, n);
        }
    })
}
