//! Ops.Trigger.IfEqualsThen (legacy)

use crate::engine::{Builder, Engine, Op, PortId, Value};

struct IfEqualsThen {
    a: PortId,
    b: PortId,
    then: PortId,
    otherwise: PortId,
}

pub fn if_equals_then(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(IfEqualsThen { a: b.in_float("Value 1", 0.0), b: b.in_float("Value 2", 0.0), then: b.out_trigger("then"), otherwise: b.out_trigger("else") })
}

impl Op for IfEqualsThen {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // loose ==: two strings compare textually, otherwise numerically
        let (a, b) = (e.get(self.a), e.get(self.b));
        let eq = match (a, b) {
            (Value::Str(x), Value::Str(y)) => x == y,
            _ => a.num() == b.num(),
        };
        let out = if eq { self.then } else { self.otherwise };
        e.trigger(out);
    }
}
