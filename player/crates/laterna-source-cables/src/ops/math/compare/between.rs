use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::boolean::bool_num;
use crate::ops::js::{js_max, js_min};

struct Between {
    value: PortId,
    n1: PortId,
    n2: PortId,
    result: PortId,
}

pub fn between(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Between { value: b.in_float("value", 2.0), n1: b.in_float("number1", 1.0), n2: b.in_float("number2", 3.0), result: b.out_number("result") };
    op.changed(b.e, 0);
    Box::new(op)
}

impl Op for Between {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let (v, a, c) = (e.num(self.value), e.num(self.n1), e.num(self.n2));
        e.set_num(self.result, bool_num(v > js_min(a, c) && v < js_max(a, c)));
    }
}
