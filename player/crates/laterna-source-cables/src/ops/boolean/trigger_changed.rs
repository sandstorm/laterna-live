//! Ops.Boolean.TriggerChangedTrue / TriggerChangedFalse

use crate::engine::{Builder, Engine, Op, PortId};

struct TriggerChanged {
    val: PortId,
    next: PortId,
    old: bool,
    /// true: fire on false -> true, false: fire on true -> false
    rising: bool,
}

fn trigger_changed(b: &mut Builder, rising: bool) -> Box<dyn Op> {
    Box::new(TriggerChanged { val: b.in_bool("Value", false), next: b.out_trigger("Next"), old: false, rising })
}

pub fn trigger_changed_true(b: &mut Builder) -> Box<dyn Op> {
    trigger_changed(b, true)
}

pub fn trigger_changed_false(b: &mut Builder) -> Box<dyn Op> {
    trigger_changed(b, false)
}

impl Op for TriggerChanged {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let new = e.bool(self.val);
        // Both JS ops toggle oldVal on every change event that is not the edge they wait for.
        if self.rising {
            if !self.old && new {
                self.old = true;
                e.trigger(self.next);
            } else {
                self.old = false;
            }
        } else if self.old && !new {
            self.old = false;
            e.trigger(self.next);
        } else {
            self.old = true;
        }
    }
}
