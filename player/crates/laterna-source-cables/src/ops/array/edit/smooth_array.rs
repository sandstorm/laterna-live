use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

/// Ops.Array.SmoothArray: moves towards the input array by diff / factor per 17 ms (CABLES.now())
struct SmoothArray {
    arr: PortId,
    mode: PortId,
    inc: PortId,
    dec: PortId,
    next: PortId,
    out: PortId,
    goal: Vec<f64>,
    cur: Vec<f64>,
    last: f64,
    up: f64,
    down: f64,
}

pub fn smooth_array(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    let arr = b.in_array("Array In");
    let mode = b.in_bool("Separate inc/dec", false);
    let inc = b.in_float("Inc factor", 4.0);
    let dec = b.in_float("Dec factor", 4.0);
    let next = b.out_trigger("Next");
    let out = b.out_array("Array Out");
    b.e.set(out, Value::Arr(Rc::new(vec![])));
    let mut op = SmoothArray { arr, mode, inc, dec, next, out, goal: vec![], cur: vec![], last: 0.0, up: 4.0, down: 4.0 };
    op.divisors(b.e);
    Box::new(op)
}

impl SmoothArray {
    fn divisors(&mut self, e: &Engine) {
        let fix = |d: f64| {
            let d = if d <= 0.0 || d.is_nan() { 0.0001 } else { d };
            if d <= 1.0 { 1.0 } else { d }
        };
        self.up = fix(e.num(self.inc));
        self.down = fix(if e.bool(self.mode) { e.num(self.dec) } else { e.num(self.inc) });
    }
    fn update(&mut self, e: &mut Engine) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let mut reset = false;
        if self.cur.len() != arr.len() {
            self.cur.resize(arr.len(), f64::NAN);
            reset = true;
        }
        let now = e.now * 1000.0;
        let mut tm = 1.0;
        if now - self.last > 500.0 || self.last == 0.0 {
            reset = true;
        } else {
            tm = (now - self.last) / 17.0;
        }
        self.last = now;
        if reset {
            self.cur.copy_from_slice(&arr);
        }
        for i in 0..arr.len() {
            let mut val = self.cur[i];
            let goal = self.goal.get(i).copied().unwrap_or(f64::NAN);
            let diff = goal - val;
            if diff >= 0.0 {
                val += diff / (self.down * tm);
            } else {
                val += diff / (self.up * tm);
            }
            if val > 0.0 && val < 0.000000001 {
                val = 0.0;
            }
            if val == 0.0 || val.is_nan() {
                val = 0.0;
            }
            self.cur[i] = val;
        }
        e.set(self.out, Value::Arr(Rc::new(self.cur.clone())));
        e.trigger(self.next);
    }
}

impl Op for SmoothArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.arr {
            if let Value::Arr(a) = e.get(self.arr) {
                if self.goal.len() < a.len() {
                    self.goal.resize(a.len(), 0.0);
                }
                for (i, v) in a.iter().enumerate() {
                    self.goal[i] = if *v == 0.0 || v.is_nan() { 0.0 } else { *v };
                }
            }
        } else if p == self.inc || p == self.dec {
            self.divisors(e);
        } else if p == self.mode {
            self.divisors(e);
            self.update(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}
