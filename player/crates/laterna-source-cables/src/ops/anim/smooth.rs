//! Ops.Anim.Smooth

use crate::engine::{Builder, Engine, Op, PortId};

struct Smooth {
    exec: PortId,
    mode: PortId,
    value: PortId,
    next: PortId,
    div_up_port: PortId,
    div_down_port: PortId,
    result: PortId,
    val: f64,
    goal: f64,
    old_val: f64,
    /// performance.now() of the last update, ms (0 = never)
    last_trigger: f64,
    div_up: f64,
    div_down: f64,
    finished: bool,
    up_down: bool,
}

pub fn smooth(b: &mut Builder) -> Box<dyn Op> {
    let exec = b.in_trigger("Update");
    let mode = b.in_float("Separate inc/dec", 0.0);
    let value = b.in_float("Value", 0.0);
    let next = b.out_trigger("Next");
    let div_up_port = b.in_float("Inc factor", 4.0);
    let div_down_port = b.in_float("Dec factor", 4.0);
    let result = b.out_number("Result");
    let mut op = Smooth { exec, mode, value, next, div_up_port, div_down_port, result, val: 0.0, goal: 0.0, old_val: 0.0, last_trigger: 0.0, div_up: 0.0, div_down: 0.0, finished: true, up_down: false };
    op.filter_changed(b.e);
    op.get_divisors(b.e);
    b.hide(mode);
    op.update(b.e);
    Box::new(op)
}

impl Smooth {
    fn filter_changed(&mut self, e: &mut Engine) {
        self.up_down = e.bool(self.mode);
        self.get_divisors(e);
        self.update(e);
    }
    fn get_divisors(&mut self, e: &Engine) {
        self.div_up = e.num(self.div_up_port);
        self.div_down = if self.up_down { e.num(self.div_down_port) } else { e.num(self.div_up_port) };
        // NaN fails `<=`, so it is tested separately, as in the JS
        if self.div_up <= 0.2 || self.div_up.is_nan() {
            self.div_up = 0.2;
        }
        if self.div_down <= 0.2 || self.div_down.is_nan() {
            self.div_down = 0.2;
        }
    }
    fn update(&mut self, e: &mut Engine) {
        let now = e.now * 1000.0;
        // tm = (now - last) / (now - last): 1, unless the two readings differ by the
        // clock's sub-microsecond step
        let tm = 1.0;
        if now - self.last_trigger > 500.0 || self.last_trigger == 0.0 {
            let v = e.num(self.value);
            self.val = if v != 0.0 && !v.is_nan() { v } else { 0.0 };
        }
        self.last_trigger = now;
        if self.val.is_nan() {
            self.val = 0.0;
        }
        let diff = self.goal - self.val;
        if diff >= 0.0 {
            self.val += diff / (self.div_down * tm);
        } else {
            self.val += diff / (self.div_up * tm);
        }
        if diff.abs() < 0.00001 {
            self.val = self.goal;
        }
        if self.val.is_nan() || self.val.is_infinite() {
            self.val = e.num(self.value);
        }
        if self.old_val != self.val {
            e.set_num(self.result, self.val);
            self.old_val = self.val;
        }
        if self.val == self.goal && !self.finished {
            self.finished = true;
            e.set_num(self.result, self.val);
        }
    }
}

impl Op for Smooth {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.value {
            self.finished = false;
            self.goal = e.num(self.value);
        } else if p == self.div_up_port || p == self.div_down_port {
            self.get_divisors(e);
        } else if p == self.mode {
            self.filter_changed(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exec {
            self.update(e);
            e.trigger(self.next);
        }
    }
}
