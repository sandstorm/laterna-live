//! Ops.Number.TriggerOnChangeNumber_v2

use crate::engine::{Builder, Engine, Op, PortId};

struct TriggerOnChangeNumberV2 {
    value: PortId,
    next: PortId,
    number: PortId,
}

pub fn trigger_on_change_number_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerOnChangeNumberV2 { value: b.in_float("Value", 0.0), next: b.out_trigger("Next"), number: b.out_number("Number") })
}

impl Op for TriggerOnChangeNumberV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.value);
        e.set_num(self.number, v);
        e.trigger(self.next);
    }
    /// op.init (after every op's onLoaded): triggers once when the value port is linked
    fn init(&mut self, e: &mut Engine) {
        if e.is_linked(self.value) {
            e.trigger(self.next);
        }
    }
}
