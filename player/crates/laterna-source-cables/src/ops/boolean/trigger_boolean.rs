use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Boolean.TriggerBoolean (legacy)
pub fn trigger_boolean(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("True"), T("false"), ON("Result", 0.0)], false, |c, ev| match ev {
        Ev::Trigger(0) => c.setv(2, Value::Bool(true)),
        Ev::Trigger(1) => c.setv(2, Value::Bool(false)),
        _ => {}
    })
}
