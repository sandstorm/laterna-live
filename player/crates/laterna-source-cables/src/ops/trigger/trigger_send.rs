//! Ops.Trigger.TriggerSend

use crate::engine::{Builder, Engine, Op, PortId};

struct TriggerSend {
    var_name: PortId,
    next: PortId,
}

pub fn trigger_send(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    let next = b.out_trigger("Next");
    Box::new(TriggerSend { var_name: b.in_string("Named Trigger", ""), next })
}

impl Op for TriggerSend {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let name = e.get(self.var_name).as_str();
        e.named_trigger_ensure(&name);
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let name = e.get(self.var_name).as_str();
        if !e.fire_named_trigger(&name) {
            return; // "unknown trigger"
        }
        e.trigger(self.next);
    }
}
