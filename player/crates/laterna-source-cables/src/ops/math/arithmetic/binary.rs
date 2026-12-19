//! Two numbers in, one out (`Binary`): Ops.Math.Divide / Subtract / Max / Min_v3.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::{js_max, js_min};

struct Binary {
    a: PortId,
    b: PortId,
    out: PortId,
    f: fn(f64, f64) -> Option<f64>,
}

impl Op for Binary {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        if let Some(v) = (self.f)(e.num(self.a), e.num(self.b)) {
            e.set_num(self.out, v);
        }
    }
}

/// number1/number2 -> result; `init` runs exec() once in the constructor like the JS op.
pub(crate) fn binary(b: &mut Builder, names: [&str; 2], da: f64, db: f64, init: bool, f: fn(f64, f64) -> Option<f64>) -> Box<dyn Op> {
    let mut op = Binary { a: b.in_float(names[0], da), b: b.in_float(names[1], db), out: b.out_number("result"), f };
    if init {
        op.changed(b.e, 0);
    }
    Box::new(op)
}

pub fn divide(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 1.0, 2.0, true, |x, y| Some(x / y))
}

pub fn subtract(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 1.0, 1.0, true, |x, y| {
        let v = x - y;
        if v.is_nan() { None } else { Some(v) }
    })
}

pub fn max(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Binary {
        a: b.in_float("value", 1.0),
        b: b.in_float("Maximum", 1.0),
        out: b.out_number("result"),
        f: |x, y| {
            let v = js_max(x, y);
            if v.is_nan() { None } else { Some(v) }
        },
    };
    op.changed(b.e, 0);
    Box::new(op)
}

pub fn min_v3(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Binary { a: b.in_float("Value 1", 1.0), b: b.in_float("Value 2", 2.0), out: b.out_number("result"), f: |x, y| Some(js_min(x, y)) };
    op.changed(b.e, 0);
    Box::new(op)
}
