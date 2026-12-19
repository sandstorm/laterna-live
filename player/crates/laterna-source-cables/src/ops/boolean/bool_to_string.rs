use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Boolean.BoolToString
pub fn bool_to_string(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[B("Boolean", false), S("False", "false"), S("True", "true"), OS("String")], true, |c, ev| match ev {
        Ev::Init => c.setv(3, Value::Str("false".into())),
        Ev::Change(_) => {
            let v = if c.b(0) { c.v(2) } else { c.v(1) };
            c.setv(3, v);
        }
        _ => {}
    })
}
