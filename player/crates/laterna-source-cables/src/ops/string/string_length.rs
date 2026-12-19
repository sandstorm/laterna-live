use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::js_number_to_string;

/// Ops.String.StringLength_v2 (UTF-16 code units, like String.length)
pub fn string_length_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), ON("Result", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            let l = match &v {
                Value::Str(s) => s.encode_utf16().count(),
                Value::Num(n) if *n != 0.0 && !n.is_nan() => js_number_to_string(*n).len(),
                Value::Bool(true) => 4,
                _ => 0,
            };
            c.set(1, l as f64);
        }
    })
}
