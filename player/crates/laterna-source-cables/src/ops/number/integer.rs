use crate::engine::{Builder, Op};
use crate::ops::math::arithmetic::MapNumber;

pub fn integer(b: &mut Builder) -> Box<dyn Op> {
    Box::new(MapNumber { input: b.in_float("Integer", 0.0), out: b.out_number("Number out"), f: f64::floor })
}
