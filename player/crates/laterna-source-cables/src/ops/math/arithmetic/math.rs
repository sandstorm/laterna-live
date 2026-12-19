//! Ops.Math.Math

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::{js_max, js_min};

struct MathOp {
    n0: PortId,
    n1: PortId,
    mode: PortId,
    out: PortId,
    f: fn(f64, f64) -> f64,
}

pub fn math(b: &mut Builder) -> Box<dyn Op> {
    let mut op = MathOp {
        n0: b.in_float("number 0", 0.0),
        n1: b.in_float("number 1", 0.0),
        mode: b.in_string("math mode", "+"),
        out: b.out_number("result"),
        f: |a, b| a + b,
    };
    op.on_filter_change(b.e);
    Box::new(op)
}

impl MathOp {
    /// onFilterChange: unknown modes keep the previous function
    fn on_filter_change(&mut self, e: &mut Engine) {
        self.f = match e.get(self.mode).as_str().as_str() {
            "+" => |a, b| a + b,
            "-" => |a, b| a - b,
            "*" => |a, b| a * b,
            "/" => |a, b| a / b,
            "%" => |a, b| a % b, // Rust's % on f64 is fmod, like JavaScript's
            "min" => js_min,
            "max" => js_max,
            _ => self.f,
        };
        self.update(e);
    }
    fn update(&mut self, e: &mut Engine) {
        let v = (self.f)(e.num(self.n0), e.num(self.n1));
        e.set_num(self.out, v);
    }
}

impl Op for MathOp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode { self.on_filter_change(e) } else { self.update(e) }
    }
}
