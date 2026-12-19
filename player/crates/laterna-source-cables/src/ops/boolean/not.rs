use crate::engine::{Builder, Op};
use crate::ops::math::arithmetic::MapNumber;

pub fn not(b: &mut Builder) -> Box<dyn Op> {
    // outBoolNum: booleans as 0/1; the input has changeAlways
    Box::new(MapNumber { input: b.in_bool("Boolean", false), out: b.out_number("Result"), f: |v| if v != 0.0 && !v.is_nan() { 0.0 } else { 1.0 } })
}
