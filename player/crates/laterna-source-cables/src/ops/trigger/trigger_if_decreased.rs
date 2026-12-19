//! Ops.Trigger.TriggerIfDecreased

use crate::engine::{Builder, Engine, Op, PortId};

struct TriggerIfDecreased {
    value: PortId,
    trigger: PortId,
    last: f64,
}

pub fn trigger_if_decreased(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerIfDecreased { value: b.in_float("Value", 0.0), trigger: b.out_trigger("Trigger"), last: -f64::MAX })
}

impl Op for TriggerIfDecreased {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.value);
        if v < self.last {
            e.trigger(self.trigger);
        }
        self.last = v;
    }
}
