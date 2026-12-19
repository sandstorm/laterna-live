//! Ops.Trigger.DelayedTrigger

use crate::engine::{Builder, Engine, Op, PortId};

struct DelayedTrigger {
    exe: PortId,
    delay: PortId,
    next: PortId,
    delaying: PortId,
    /// due time of the pending setTimeout (lastTimeout)
    due: Option<f64>,
}

pub fn delayed_trigger(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let delay = b.in_float("delay", 1.0);
    b.in_trigger("Cancel");
    let next = b.out_trigger("next");
    let delaying = b.out_number("Delaying"); // outBoolNum
    b.before_frame();
    Box::new(DelayedTrigger { exe, delay, next, delaying, due: None })
}

impl Op for DelayedTrigger {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            e.set_num(self.delaying, 1.0);
            self.due = Some(e.timeout_due(e.num(self.delay)));
        } else {
            self.due = None;
            e.set_num(self.delaying, 0.0);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            e.set_num(self.delaying, 0.0);
            e.trigger(self.next);
            e.timer_now = prev;
        }
    }
}
