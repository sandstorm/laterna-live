use crate::engine::{Builder, Op};
use crate::ops::number::Number;

/// Ops.Value.Number (old name of Ops.Number.Number)
pub fn value_number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Number { v: b.in_float("value", 0.0), out: b.out_number("result") })
}
