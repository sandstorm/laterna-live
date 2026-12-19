//! Ops.Math.MathExpression: a formula of the inputs, parsed and evaluated like the JavaScript op's.

mod expr;
mod math_expression;

use crate::ops::Registry;
use math_expression::math_expression;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.MathExpression", math_expression);
}
