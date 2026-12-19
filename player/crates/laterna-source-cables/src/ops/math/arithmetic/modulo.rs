//! Ops.Math.Modulo / Abs, Ops.Math.Compare.Equals, Ops.Number.Integer, Ops.Boolean.Not

use crate::engine::{Builder, Engine, Op, PortId};

struct Modulo {
    a: PortId,
    b: PortId,
    pingpong: PortId,
    out: PortId,
}

pub fn modulo(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Modulo { a: b.in_float("number1", 1.0), b: b.in_float("number2", 2.0), pingpong: b.in_bool("pingpong", false), out: b.out_number("result") };
    op.changed(b.e, 0);
    Box::new(op)
}

impl Op for Modulo {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.pingpong {
            return; // only swaps the function (its JS onChange calls it without arguments)
        }
        let (n1, n2) = (e.num(self.a), e.num(self.b));
        let v = if e.bool(self.pingpong) {
            let cycle = 2.0 * n2;
            let i = n1 % cycle;
            if i >= n2 { cycle - i } else { i }
        } else {
            let r = ((n1 % n2) + n2) % n2;
            if r.is_nan() { 0.0 } else { r }
        };
        e.set_num(self.out, v);
    }
}
