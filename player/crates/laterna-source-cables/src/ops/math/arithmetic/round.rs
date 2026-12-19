//! Ops.Math.Round

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::js_round;

struct Round {
    number: PortId,
    dec_places: PortId,
    result: PortId,
    decm: f64,
}

pub fn round(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Round { number: b.in_float("number", 0.0), dec_places: b.in_float("Decimal Places", 0.0), result: b.out_number("result"), decm: 0.0 };
    op.changed(b.e, op.dec_places); // updateDecm() in the constructor
    Box::new(op)
}

impl Op for Round {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.dec_places {
            self.decm = 10f64.powf(e.num(self.dec_places));
        }
        let v = js_round(e.num(self.number) * self.decm) / self.decm;
        e.set_num(self.result, v);
    }
}
