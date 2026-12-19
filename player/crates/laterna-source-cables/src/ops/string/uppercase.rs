use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::js_number_to_string;

/// Ops.String.Uppercase_v2
pub fn uppercase_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), B("Capitalize", false), OS("Result")], false, |c, ev| {
        if let Ev::Change(_) = ev {
            let v = c.v(0);
            let s = match &v {
                Value::Num(n) => js_number_to_string(*n),
                v => v.as_str(),
            };
            let truthy = match &v {
                Value::Str(s) => !s.is_empty(),
                Value::Num(n) => *n != 0.0 && !n.is_nan(),
                Value::Bool(b) => *b,
                Value::None => false,
                _ => true,
            };
            let r = if !truthy {
                String::new()
            } else if c.b(1) {
                let mut ch = s.chars();
                match ch.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                    None => String::new(),
                }
            } else {
                s.to_uppercase()
            };
            c.setv(2, Value::Str(r.into()));
        }
    })
}
