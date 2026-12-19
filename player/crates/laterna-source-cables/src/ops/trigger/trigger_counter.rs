//! Ops.Trigger.TriggerCounter

use crate::engine::{Builder, Engine, Op, PortId};

struct TriggerCounter {
    exe: PortId,
    trigger: PortId,
    num: PortId,
    n: f64,
}

pub fn trigger_counter(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerCounter { exe: b.in_trigger("exe"), trigger: { b.in_trigger("reset"); b.out_trigger("trigger") }, num: b.out_number("timesTriggered"), n: 0.0 })
}

impl TriggerCounter {
    fn reset(&mut self, e: &mut Engine) {
        self.n = 0.0;
        e.set_num(self.num, 0.0);
    }
}

impl Op for TriggerCounter {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            self.n += 1.0;
            e.set_num(self.num, self.n);
            e.trigger(self.trigger);
        } else {
            self.reset(e);
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.reset(e); // op.onLoaded = doReset
    }
}
