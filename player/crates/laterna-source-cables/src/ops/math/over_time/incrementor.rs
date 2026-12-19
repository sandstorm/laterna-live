//! Ops.Math.Incrementor

use crate::engine::{Builder, Engine, Op, PortId, Value};

struct Incrementor {
    increment: PortId,
    decrement: PortId,
    limit: PortId,
    length: PortId,
    step: PortId,
    mode: PortId,
    default: PortId,
    reset: PortId,
    out_changed: PortId,
    value: PortId,
    out_restarted: PortId,
    val: f64,
    stop: bool,
}

pub fn incrementor(b: &mut Builder) -> Box<dyn Op> {
    let op = Incrementor {
        increment: b.in_trigger("Increment"),
        decrement: b.in_trigger("Decrement"),
        limit: b.in_bool("Limit", false),
        length: b.in_float("Length", 0.0),
        step: b.in_float("Step", 1.0),
        mode: b.in_string("Mode", "Rewind"),
        default: b.in_float("Default", 0.0),
        reset: b.in_trigger("Reset"),
        out_changed: b.out_trigger("Changed"),
        value: b.out_number("Value"),
        out_restarted: b.out_trigger("Restarted"),
        val: 0.0,
        stop: false,
    };
    b.e.set_num(op.length, 10.0);
    b.e.set_num(op.value, 0.0);
    Box::new(op)
}

impl Incrementor {
    fn do_reset(&mut self, e: &mut Engine) {
        e.set(self.value, Value::None);
        self.val = e.num(self.default);
        e.set_num(self.value, self.val);
        e.trigger(self.out_restarted);
    }
}

impl Op for Incrementor {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.default {
            self.do_reset(e);
        } else if p == self.mode {
            match e.get(self.mode).as_str().as_str() {
                "Rewind" => self.stop = false,
                "Stop at Max" => self.stop = true,
                _ => {}
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        let len = e.num(self.length);
        if p == self.reset {
            self.do_reset(e);
        } else if p == self.decrement {
            self.val -= e.num(self.step);
            if e.bool(self.limit) && self.val < 0.0 {
                self.val = if self.stop { 0.0 } else { len - 1.0 };
            }
            e.set_num(self.value, self.val);
            e.trigger(self.out_changed);
        } else if p == self.increment {
            self.val += e.num(self.step);
            if e.bool(self.limit) && self.val >= len {
                if self.stop {
                    self.val = len - 1.0;
                } else {
                    self.val = 0.0;
                    e.trigger(self.out_restarted);
                }
            }
            e.set_num(self.value, self.val);
            e.trigger(self.out_changed);
        }
    }
}
