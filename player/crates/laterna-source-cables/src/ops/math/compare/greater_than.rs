//! Ops.Math.Compare.GreaterThan / LessThan / Between

use crate::engine::{Builder, Op};
use crate::ops::boolean::bool_num;
use crate::ops::math::arithmetic::binary;

pub fn greater_than(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 0.0, 0.0, false, |x, y| Some(bool_num(x > y)))
}
