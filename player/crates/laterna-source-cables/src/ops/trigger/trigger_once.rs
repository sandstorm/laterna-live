//! Ops.Trigger.TriggerOnce

use crate::engine::{Builder, Engine, Op, PortId};

struct TriggerOnce {
    exe: PortId,
    next: PortId,
    out: PortId,
    triggered: bool,
}

pub fn trigger_once(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("Exec");
    b.in_trigger("Reset");
    // outBoolNum: booleans are stored as 0/1
    Box::new(TriggerOnce { exe, next: b.out_trigger("Next"), out: b.out_number("Was Triggered"), triggered: false })
}

impl Op for TriggerOnce {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            if self.triggered {
                return;
            }
            self.triggered = true;
            e.trigger(self.next);
            e.set_num(self.out, 1.0);
        } else {
            self.triggered = false;
            e.set_num(self.out, 0.0);
        }
    }
}
