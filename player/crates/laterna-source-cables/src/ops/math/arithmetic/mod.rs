//! Ops.Math.*: arithmetic, rounding and the generic Math op.

mod binary;
mod combine_numbers;
mod difference;
mod func_unary;
mod map_number;
mod math;
mod modulo;
mod multiply_3_numbers;
mod number_divisible;
mod pow;
mod round;
mod round_even;
mod sign;
mod unary;

pub(crate) use binary::binary;
pub(crate) use combine_numbers::CombineNumbers;
pub(crate) use func_unary::func_unary;
pub(crate) use map_number::MapNumber;

use crate::ops::Registry;
use binary::{divide, max, min_v3, subtract};
use combine_numbers::{multiply, sum};
use difference::difference;
use func_unary::{ceil, exp, fract, log, sqrt};
use map_number::abs;
use math::math;
use modulo::modulo;
use multiply_3_numbers::multiply_3_numbers;
use number_divisible::number_divisible;
use pow::pow;
use round::round;
use round_even::round_even_v2;
use sign::sign;
use unary::{flip_sign, floor, one_minus};

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Abs", abs);
    r.insert("Ops.Math.Ceil", ceil);
    r.insert("Ops.Math.Difference", difference);
    r.insert("Ops.Math.Divide", divide);
    r.insert("Ops.Math.Exp", exp);
    r.insert("Ops.Math.FlipSign", flip_sign);
    r.insert("Ops.Math.Floor", floor);
    r.insert("Ops.Math.Fract", fract);
    r.insert("Ops.Math.Log", log);
    r.insert("Ops.Math.Math", math);
    r.insert("Ops.Math.Max", max);
    r.insert("Ops.Math.Min_v3", min_v3);
    r.insert("Ops.Math.Modulo", modulo);
    r.insert("Ops.Math.Multiply", multiply);
    r.insert("Ops.Math.Multiply3Numbers", multiply_3_numbers);
    r.insert("Ops.Math.NumberDivisible", number_divisible);
    r.insert("Ops.Math.OneMinus", one_minus);
    r.insert("Ops.Math.Pow", pow);
    r.insert("Ops.Math.Round", round);
    r.insert("Ops.Math.RoundEven_v2", round_even_v2);
    r.insert("Ops.Math.Sign", sign);
    r.insert("Ops.Math.Sqrt", sqrt);
    r.insert("Ops.Math.Subtract", subtract);
    r.insert("Ops.Math.Sum", sum);
}
