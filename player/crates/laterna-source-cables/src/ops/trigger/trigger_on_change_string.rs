//! Ops.Trigger.TriggerOnChangeString; its `TriggerOnChange` also runs Ops.Value.TriggerOnChangeNumber (legacy)

use crate::engine::{Builder, Engine, Op, PortId};

/// inval.onChange: copy to the output, then trigger.
pub(crate) struct TriggerOnChange {
    pub(crate) input: PortId,
    pub(crate) next: PortId,
    pub(crate) out: PortId,
}

pub fn trigger_on_change_string(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_string("String", "");
    Box::new(TriggerOnChange { input, next: b.out_trigger("Changed"), out: b.out_string("Result") })
}

impl Op for TriggerOnChange {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
        e.trigger(self.next);
    }
}
