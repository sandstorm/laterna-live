//! Ops.Trigger.GateTrigger

use crate::engine::{Builder, Engine, Op, PortId};

struct GateTrigger {
    pass: PortId,
    out: PortId,
}

pub fn gate_trigger(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(GateTrigger { pass: b.in_bool("Pass Through", true), out: b.out_trigger("Trigger out") })
}

impl Op for GateTrigger {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.pass) {
            e.trigger(self.out);
        }
    }
}
