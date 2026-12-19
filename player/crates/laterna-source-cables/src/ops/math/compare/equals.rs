use crate::engine::{Builder, Op};
use crate::ops::math::arithmetic::CombineNumbers;

pub fn equals(b: &mut Builder) -> Box<dyn Op> {
    let mut op = CombineNumbers { a: b.in_float("number1", 1.0), b: b.in_float("number2", 1.0), out: b.out_number("result"), f: |x, y| Some(if x == y { 1.0 } else { 0.0 }) };
    op.changed(b.e, 0);
    Box::new(op)
}
