//! Ops.Trigger.TriggerButton / Ops.Trigger.TriggerExtender

use crate::engine::{Builder, Engine, Op, PortId};

struct PassTrigger {
    next: PortId,
}

pub fn trigger_button(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    Box::new(PassTrigger { next: b.out_trigger("Next") })
}

pub fn trigger_extender(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(PassTrigger { next: b.out_trigger("Next") })
}

impl Op for PassTrigger {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.trigger(self.next);
    }
}
