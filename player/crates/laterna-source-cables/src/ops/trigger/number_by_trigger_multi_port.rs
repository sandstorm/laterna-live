use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId};
use crate::ops::multiport::Multi;

/// Ops.Trigger.NumberByTriggerMultiPort_v2
struct NumberByTrigger {
    inputs: Multi,
    out: PortId,
}

pub fn number_by_trigger_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let inputs = Multi::new(b, "Trigger", Dir::In, Kind::Trigger, 2);
    b.out_trigger("Next");
    let out = b.out_number("Number Triggered");
    Box::new(NumberByTrigger { inputs, out })
}

impl Op for NumberByTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.inputs.index(p) {
            e.set_num(self.out, i as f64);
        }
    }
}
