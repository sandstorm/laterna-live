//! Ops.Trigger.Interval

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::boolean::BoolIn;

/// A chain of setTimeouts (Engine::timeout_due): fires before the frame once due; the next timeout is
/// started inside the callback, so it counts from the due time.
struct Interval {
    interval: PortId,
    trigger: PortId,
    active: BoolIn,
    /// due time of the pending timeout (timeOutId != -1), on the browser clock
    due: Option<f64>,
}

pub fn interval(b: &mut Builder) -> Box<dyn Op> {
    // interval.set(1000) runs before interval.onChange is assigned
    let interval = b.in_float("interval", 1000.0);
    let trigger = b.out_trigger("trigger");
    let active = BoolIn::new(b, "Active", true);
    let mut op = Interval { interval, trigger, active, due: None };
    op.exec(b.e); // exec() at the end of the constructor
    b.before_frame();
    Box::new(op)
}

impl Interval {
    fn exec(&mut self, e: &mut Engine) {
        if !e.bool(self.active.port) || self.due.is_some() {
            return;
        }
        self.due = Some(e.timeout_due(e.num(self.interval) / 1000.0));
    }
}

impl Op for Interval {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.active.port {
            if !self.active.changed(e) {
                return;
            }
            self.due = None; // clearTimeout
            self.exec(e);
        } else if p == self.interval {
            self.exec(e);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        while let Some(due) = self.due {
            if due > now {
                break;
            }
            self.due = None;
            let prev = e.timer_now.replace(due);
            e.trigger(self.trigger);
            self.exec(e);
            e.timer_now = prev;
        }
    }
}
