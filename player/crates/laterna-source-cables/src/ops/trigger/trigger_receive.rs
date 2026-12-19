//! Ops.Trigger.TriggerReceive

use crate::engine::{Builder, Engine, Op, OpId, PortId, Value};

struct TriggerReceive {
    op: OpId,
    next: PortId,
    var_name: PortId,
    old_name: Option<String>,
}

pub fn trigger_receive(b: &mut Builder) -> Box<dyn Op> {
    let next = b.out_trigger("Triggered");
    Box::new(TriggerReceive { op: b.op, next, var_name: b.in_string("Named Trigger", ""), old_name: None })
}

impl Op for TriggerReceive {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // `if (oldName)`: an empty name is falsy
        if let Some(old) = self.old_name.take().filter(|s| !s.is_empty()) {
            e.named_trigger_remove(&old, self.op);
        }
        let name = e.get(self.var_name).as_str();
        e.named_trigger_add(&name, self.op);
        self.old_name = Some(name);
    }
    fn called(&mut self, e: &mut Engine, _args: &Value) {
        e.trigger(self.next);
    }
}
