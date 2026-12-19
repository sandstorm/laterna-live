//! Ops.Array.Math.* and the element-wise Ops.Array.* arithmetic and logic ops.

mod array3_sum;
mod array_clamp;
mod array_divide;
mod array_logic;
mod array_logic_array;
mod array_math;
mod array_math_array;
mod array_multiply;
mod array_sin;
mod array_smooth_step;
mod array_sum;
mod array_sum_previous;
mod array_sum_up;
mod element_wise;
mod map_range_array;
mod math_array_math_array;

use crate::ops::Registry;
use array3_sum::array3_sum;
use array_clamp::array_clamp;
use array_divide::array_divide;
use array_logic::array_logic;
use array_logic_array::array_logic_array;
use array_math::array_math;
use array_math_array::array_math_array;
use array_multiply::array_multiply;
use array_sin::array_sin;
use array_smooth_step::array_smooth_step;
use array_sum::array_sum;
use array_sum_previous::array_sum_previous;
use array_sum_up::array_sum_up;
use element_wise::{array_abs, array_ceil, array_floor, array_fract, array_max, array_min, array_modulo, array_pow, array_sqrt};
use map_range_array::map_range_array;
use math_array_math_array::math_array_math_array;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.ArrayAbs", array_abs);
    r.insert("Ops.Array.ArrayDivide", array_divide);
    r.insert("Ops.Array.ArrayLogic", array_logic);
    r.insert("Ops.Array.ArrayLogicArray", array_logic_array);
    r.insert("Ops.Array.ArrayMath", array_math);
    r.insert("Ops.Array.ArrayMathArray", array_math_array);
    r.insert("Ops.Array.ArrayMultiply", array_multiply);
    r.insert("Ops.Array.ArraySmoothStep", array_smooth_step);
    r.insert("Ops.Array.ArraySum", array_sum);
    r.insert("Ops.Array.ArraySumPrevious", array_sum_previous);
    r.insert("Ops.Array.MapRangeArray", map_range_array);
    r.insert("Ops.Array.Math.Array3Sum", array3_sum);
    r.insert("Ops.Array.Math.ArrayCeil", array_ceil);
    r.insert("Ops.Array.Math.ArrayClamp", array_clamp);
    r.insert("Ops.Array.Math.ArrayFloor", array_floor);
    r.insert("Ops.Array.Math.ArrayFract", array_fract);
    r.insert("Ops.Array.Math.ArrayMathArray", math_array_math_array);
    r.insert("Ops.Array.Math.ArrayMax", array_max);
    r.insert("Ops.Array.Math.ArrayMin", array_min);
    r.insert("Ops.Array.Math.ArrayModulo", array_modulo);
    r.insert("Ops.Array.Math.ArrayMultiply", array_multiply);
    r.insert("Ops.Array.Math.ArrayPow", array_pow);
    r.insert("Ops.Array.Math.ArraySin", array_sin);
    r.insert("Ops.Array.Math.ArraySqrt", array_sqrt);
    r.insert("Ops.Array.Math.ArraySumUp", array_sum_up);
}
