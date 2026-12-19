use crate::engine::{Builder, Engine, Op, PortId};

pub(crate) struct Number {
    pub(crate) v: PortId,
    pub(crate) out: PortId,
}

pub fn number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Number { v: b.in_float("value", 0.0), out: b.out_number("result") })
}

impl Op for Number {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.v);
        e.set_num(self.out, v);
    }
}
