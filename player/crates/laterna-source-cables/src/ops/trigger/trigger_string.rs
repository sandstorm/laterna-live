//! Ops.Trigger.TriggerString / Ops.Trigger.TriggerNumber

use crate::engine::{Builder, Engine, Op, PortId};

/// On trigger: copy `input` to the changeAlways output, then trigger next.
struct TriggerValue {
    input: PortId,
    next: PortId,
    out: PortId,
}

pub fn trigger_string(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Trigger");
    let input = b.in_string("String", "");
    let next = b.out_trigger("Next");
    let out = b.out_string("Result");
    b.change_always(out);
    Box::new(TriggerValue { input, next, out })
}

pub fn trigger_number(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Set");
    let input = b.in_float("Number", 0.0);
    let next = b.out_trigger("Next");
    let out = b.out_number("Out Value");
    b.change_always(out);
    Box::new(TriggerValue { input, next, out })
}

impl Op for TriggerValue {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
        e.trigger(self.next);
    }
}
