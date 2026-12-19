//! Ops.Boolean.MonoFlop

use crate::engine::{Builder, Engine, Op, PortId, Value};

struct MonoFlop {
    trigger: PortId,
    duration: PortId,
    value_true: PortId,
    value_false: PortId,
    reset: PortId,
    activated: PortId,
    ended: PortId,
    result: PortId,
    /// due time of the pending setTimeout
    due: Option<f64>,
}

pub fn mono_flop(b: &mut Builder) -> Box<dyn Op> {
    let trigger = b.in_trigger("Trigger");
    let duration = b.in_float("Duration", 1.0);
    let value_true = b.in_float("Value True", 1.0);
    let value_false = b.in_float("Value False", 0.0);
    let reset = b.in_trigger("Reset");
    let activated = b.out_trigger("Activated");
    let ended = b.out_trigger("Ended");
    let result = b.out_number("Result");
    b.e.set(result, Value::Bool(false));
    b.before_frame();
    Box::new(MonoFlop { trigger, duration, value_true, value_false, reset, activated, ended, result, due: None })
}

impl Op for MonoFlop {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            let v = e.get(self.value_false).clone();
            e.set(self.result, v);
            self.due = None;
        } else if p == self.trigger {
            // result.get() == valueFalse.get() (false == 0 in JS)
            if e.get(self.result).num() == e.num(self.value_false) {
                e.trigger(self.activated);
            }
            let v = e.get(self.value_true).clone();
            e.set(self.result, v);
            self.due = Some(e.timeout_due(e.num(self.duration)));
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            let v = e.get(self.value_false).clone();
            e.set(self.result, v);
            e.trigger(self.ended);
            e.timer_now = prev;
        }
    }
}
