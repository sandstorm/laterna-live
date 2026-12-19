//! Ops.Math.DeltaSum

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::parse_float;

struct DeltaSum {
    val: PortId,
    def: PortId,
    mul: PortId,
    reset: PortId,
    limit: PortId,
    min: PortId,
    max: PortId,
    rubber: PortId,
    out: PortId,
    value: f64,
    /// rubberband release timeout (300 ms)
    due: Option<f64>,
}

pub fn delta_sum(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Delta Value", 0.0);
    b.change_always(val);
    let mut op = DeltaSum {
        val,
        def: b.in_float("Default Value", 0.0),
        mul: b.in_float("Multiply", 1.0),
        reset: b.in_trigger("Reset"),
        limit: b.in_bool("Limit", false),
        min: b.in_float("Min", 0.0),
        max: b.in_float("Max", 100.0),
        rubber: b.in_float("Rubberband", 0.0),
        out: b.out_number("Absolute Value"),
        value: 0.0,
        due: None,
    };
    b.before_frame();
    op.update(b.e);
    Box::new(op)
}

impl DeltaSum {
    fn update(&mut self, e: &mut Engine) {
        if e.bool(self.limit) {
            let rubber = e.num(self.rubber);
            let (minr, maxr) = (e.num(self.min) - rubber, e.num(self.max) + rubber);
            if self.value < minr {
                self.value = minr;
            }
            if self.value > maxr {
                self.value = maxr;
            }
            if rubber != 0.0 {
                self.due = Some(e.timeout_due(0.3));
            }
        }
        e.set_num(self.out, self.value);
    }
    fn reset(&mut self, e: &mut Engine) {
        let mut v = e.num(self.def);
        if v.is_nan() {
            v = 0.0;
        }
        if e.bool(self.limit) {
            v = e.num(self.min).max(v);
            v = e.num(self.max).min(v);
        }
        self.value = v;
        self.update(e);
    }
}

impl Op for DeltaSum {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.def {
            self.reset(e);
        } else if p == self.limit || p == self.min || p == self.max {
            self.update(e);
        } else if p == self.val {
            let mut v = parse_float(&e.get(self.val).as_str());
            let rubber = e.num(self.rubber);
            if e.bool(self.limit) && rubber != 0.0 {
                let (min, max) = (e.num(self.min), e.num(self.max));
                let (minr, maxr) = (min - rubber, max + rubber);
                if self.value < min {
                    let aa = (self.value - minr).abs() / rubber;
                    v *= aa * aa;
                }
                if self.value > max {
                    let aa = (maxr - self.value).abs() / rubber;
                    v *= aa * aa;
                }
            }
            self.value += v * e.num(self.mul);
            self.update(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.reset(e);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if let Some(due) = self.due.filter(|d| *d <= now) {
            self.due = None;
            let prev = e.timer_now.replace(due);
            let (min, max) = (e.num(self.min), e.num(self.max));
            if self.value < min {
                self.value = min;
            }
            if self.value > max {
                self.value = max;
            }
            e.set_num(self.out, self.value);
            e.timer_now = prev;
        }
    }
}
