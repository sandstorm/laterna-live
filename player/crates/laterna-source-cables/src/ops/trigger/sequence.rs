//! Ops.Trigger.Sequence

use crate::engine::{Builder, Engine, Op, PortId};

struct Sequence {
    triggers: Vec<PortId>,
}

pub fn sequence(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    b.in_trigger("Clean up connections");
    let mut triggers = vec![];
    for i in 0..16 {
        triggers.push(b.out_trigger(&format!("trigger {}", i)));
        if i < 15 {
            b.in_trigger(&format!("exe {}", i));
        }
    }
    Box::new(Sequence { triggers })
}

impl Op for Sequence {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.ports[p].name == "Clean up connections" {
            return;
        }
        for &t in &self.triggers {
            e.trigger(t);
        }
    }
}
