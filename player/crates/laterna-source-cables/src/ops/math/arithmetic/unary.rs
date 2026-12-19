//! One number in, one out (`Unary`): Ops.Math.OneMinus / FlipSign / Floor.

use crate::engine::{Builder, Engine, Op, PortId};

/// One float input -> one number output through f; `init` runs update() in the constructor.
pub(crate) struct Unary {
    pub(crate) v: PortId,
    pub(crate) out: PortId,
    pub(crate) f: fn(f64) -> f64,
}

impl Op for Unary {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = (self.f)(e.num(self.v));
        e.set_num(self.out, v);
    }
}

pub(crate) fn unary(b: &mut Builder, names: [&str; 2], d: f64, init: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
    let mut op = Unary { v: b.in_float(names[0], d), out: b.out_number(names[1]), f };
    if init {
        op.changed(b.e, 0);
    }
    Box::new(op)
}

pub fn one_minus(b: &mut Builder) -> Box<dyn Op> {
    unary(b, ["Value", "Result"], 0.0, true, |x| 1.0 - x)
}

pub fn flip_sign(b: &mut Builder) -> Box<dyn Op> {
    unary(b, ["Value", "Result"], 1.0, true, |x| -x)
}

pub fn floor(b: &mut Builder) -> Box<dyn Op> {
    unary(b, ["Number", "Result"], 0.0, false, f64::floor)
}
