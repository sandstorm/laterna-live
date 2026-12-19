//! `MapNumber`: one input mapped to one output, onChange (Ops.Math.Abs here; also Modulo, Ops.Math.Compare.Equals,
//! Ops.Number.Integer, Ops.Boolean.Not).

use crate::engine::{Builder, Engine, Op, PortId};

pub(crate) struct MapNumber {
    pub(crate) input: PortId,
    pub(crate) out: PortId,
    pub(crate) f: fn(f64) -> f64,
}

impl Op for MapNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = (self.f)(e.num(self.input));
        e.set_num(self.out, v);
    }
}

pub fn abs(b: &mut Builder) -> Box<dyn Op> {
    Box::new(MapNumber { input: b.in_float("number", 0.0), out: b.out_number("result"), f: f64::abs })
}
