//! Ops.Math.Tangent / Cosine.

use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

/// Tangent / Cosine: amplitude * f(value * frequency + phase); "asine" switches to the inverse
fn trig_op(b: &mut Builder, f: fn(f64) -> f64, inv: fn(f64) -> f64, recalc: &'static [usize]) -> Box<dyn Op> {
    let mut calc = f;
    let ports = [F("Value", 0.0), F("Phase", 0.0), F("Frequency", 1.0), F("Amplitude", 1.0), B("asine", false), ON("Result", 0.0)];
    func(b, &ports, false, move |c, ev| {
        if ev.changed(&[4]) {
            calc = if c.b(4) { inv } else { f };
        } else if ev.changed(recalc) {
            let r = c.n(3) * calc(c.n(0) * c.n(2) + c.n(1));
            c.set(5, r);
        }
    })
}

pub fn tangent(b: &mut Builder) -> Box<dyn Op> {
    trig_op(b, f64::tan, f64::atan, &[0])
}

pub fn cosine(b: &mut Builder) -> Box<dyn Op> {
    trig_op(b, f64::cos, f64::acos, &[0, 1, 2, 3])
}
