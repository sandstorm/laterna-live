//! trigger multi-ports

use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId};
use crate::ops::multiport::Multi;

/// Ops.Trigger.SequenceMultiPort_v2: any input triggers every output in order
struct SequenceMulti {
    inputs: Multi,
    outputs: Multi,
}

pub fn sequence_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let inputs = Multi::new(b, "Input", Dir::In, Kind::Trigger, 4);
    let outputs = Multi::new(b, "Output", Dir::Out, Kind::Trigger, 4);
    Box::new(SequenceMulti { inputs, outputs })
}

impl Op for SequenceMulti {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if self.inputs.index(p).is_some() {
            for o in self.outputs.ports().to_vec() {
                e.trigger(o);
            }
        }
    }
}
