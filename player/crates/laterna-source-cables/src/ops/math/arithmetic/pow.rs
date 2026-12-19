//! Ops.Math.Pow
//! exponent.set(2) runs before onChange is assigned, so nothing is computed until a port changes.

use crate::engine::{Builder, Op};
use super::combine_numbers::CombineNumbers;

pub fn pow(b: &mut Builder) -> Box<dyn Op> {
    Box::new(CombineNumbers {
        a: b.in_float("Base", 0.0),
        b: b.in_float("Exponent", 2.0),
        out: b.out_number("Result"),
        f: |x, y| {
            // JS Math.pow(±1, NaN) is NaN, Rust's powf gives 1
            let r = if y.is_nan() { f64::NAN } else { x.powf(y) };
            Some(if r.is_nan() { 0.0 } else { r })
        },
    })
}
