use crate::engine::{Builder, Dir, Kind, Op, Value};
use crate::ops::multiport::{Multi, multi_op, truthy};
use super::and::BoolOp;

/// Ops.Boolean.Or_v2
pub fn or_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Booleans", Dir::In, Kind::Value, 6);
    let out = b.out_number("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        let any = o.multi.ports().iter().any(|p| truthy(e.get(*p)));
        e.set(o.outs[0], Value::Bool(any));
    })
}

pub fn bool_or(b: &mut Builder) -> Box<dyn Op> {
    let ins = (1..=10).map(|i| b.in_bool(&format!("bool {i}"), false)).collect();
    Box::new(BoolOp { ins, out: b.out_number("result"), and: false })
}
