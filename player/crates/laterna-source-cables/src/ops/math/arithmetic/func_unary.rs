//! One number in, one out through `func`: Ops.Math.Ceil / Exp / Log / Sqrt / Fract.

use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

/// one input, one output: result = f(x), NaN -> 0 when `nan0`
pub(crate) fn func_unary(b: &mut Builder, i: &'static str, o: &'static str, nan0: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
    func(b, &[F(i, 0.0), ON(o, 0.0)], false, move |c, ev| {
        if ev.changed(&[0]) {
            let mut r = f(c.n(0));
            if nan0 && r.is_nan() {
                r = 0.0;
            }
            c.set(1, r);
        }
    })
}

pub fn ceil(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Number", "Result", false, f64::ceil)
}

pub fn exp(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "number", "result", true, f64::exp)
}

pub fn log(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "number", "result", true, f64::ln)
}

pub fn sqrt(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "number", "result", true, f64::sqrt)
}

pub fn fract(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Value", "Result", false, |v| v - v.floor())
}
