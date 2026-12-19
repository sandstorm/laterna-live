//! Ops.Math.Degrees / Radians.

use crate::engine::{Builder, Op};
use crate::ops::math::arithmetic::func_unary;
use super::js_math::PI;

pub fn degrees(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Radians", "Result", false, |v| v * 180.0 / PI)
}

pub fn radians(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Degrees", "Result", false, |v| v * PI / 180.0)
}
