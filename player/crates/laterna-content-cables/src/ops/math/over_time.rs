//! Ops.Math.*: ops that keep state between changes (accumulators, deltas, min/max since reset, averages).

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};

/// Ops.Math.Accumulator: adds "Add to number" * multiplier per 100 ms of performance.now()
pub fn accumulator(b: &mut Builder) -> Box<dyn Op> {
    let mut last = b.e.now * 1000.0;
    let mut current = 0.0;
    let mut first = true;
    let ports = [T("Trigger in"), F("Add to number", 0.0), F("Multiplier to add number", 1.0), F("Default Value", 1.0), T("Set Default Value"), ON("Current value", 0.0)];
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Trigger(4) => {
            current = c.n(3);
            c.set(5, current);
            first = true;
        }
        Ev::Trigger(0) => {
            let now = c.e.now * 1000.0;
            if !first {
                let diff = (now - last) / 100.0;
                current += c.n(1) * diff * c.n(2);
                c.set(5, current);
            }
            last = now;
            first = false;
        }
        _ => {}
    })
}

// Ops.Math.DeltaSum ----------------------------------------------------------------------------------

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
            let mut v = crate::ops::js::parse_float(&e.get(self.val).as_str());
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

pub fn is_number_rising(b: &mut Builder) -> Box<dyn Op> {
    let mut last = 0.0;
    func(b, &[F("Number", 0.0), ON("Rising", 0.0)], false, move |c, ev| {
        if ev.changed(&[0]) {
            let v = c.n(0);
            c.set_bool(1, v > last);
            last = v;
        }
    })
}

pub fn add_up(b: &mut Builder) -> Box<dyn Op> {
    let mut value = 0.0;
    func(b, &[F("Number", 0.0), T("Add"), T("Reset"), ON("Result", 0.0)], false, move |c, ev| match ev {
        Ev::Trigger(1) => {
            value += c.n(0);
            c.set(3, value);
        }
        Ev::Trigger(2) => {
            value = 0.0;
            c.set(3, value);
        }
        _ => {}
    })
}

pub fn average_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut has_value = false;
    func(b, &[F("number", 0.0), F("Smooth", 0.8), ON("result", 0.0)], false, move |c, ev| {
        if ev.changed(&[0]) {
            let value = c.n(0);
            if !has_value {
                has_value = true;
                c.set(2, value);
                return;
            }
            let amount = c.n(1);
            let r = c.n(2) * amount + value * (1.0 - amount);
            c.set(2, r);
        }
    })
}

pub fn delta(b: &mut Builder) -> Box<dyn Op> {
    let (mut old, mut first) = (0.0, true);
    func(b, &[F("Value", 0.0), B("Change Always", false), T("Reset"), ON("Delta", 0.0)], false, move |c, ev| match ev {
        Ev::Change(1) => {
            let p = c.port(0);
            c.e.ports[p].change_always = c.b(1);
        }
        Ev::Trigger(2) => first = true,
        Ev::Change(0) => {
            let v = c.n(0);
            let change = old - v;
            old = v;
            if first {
                first = false;
                return;
            }
            c.set(3, change);
        }
        _ => {}
    })
}

/// MaxSinceReset_v2 / MinSinceReset_v2
fn since_reset(b: &mut Builder, out: &'static str, max: bool) -> Box<dyn Op> {
    let (mut first, mut last) = (true, 0.0);
    func(b, &[F("Value", 0.0), T("Reset"), ON(out, 0.0)], true, move |c, ev| {
        let reset = matches!(ev, Ev::Init | Ev::Trigger(1) | Ev::Link(0));
        if reset {
            first = true;
        }
        if reset || ev.changed(&[0]) {
            let v = c.n(0);
            last = if first { v } else if max { js_max(last, v) } else { js_min(last, v) };
            c.set(2, last);
            first = false;
        }
    })
}

pub fn max_since_reset_v2(b: &mut Builder) -> Box<dyn Op> {
    since_reset(b, "Maximum", true)
}

pub fn min_since_reset_v2(b: &mut Builder) -> Box<dyn Op> {
    since_reset(b, "Minimum", false)
}

pub fn simple_moving_average(b: &mut Builder) -> Box<dyn Op> {
    let mut buffer: Vec<Option<f64>> = vec![];
    let mut index = 0usize;
    let op = func(b, &[F("Value", 0.0), F("Number of Values", 10.0), ON("Result", 0.0)], true, move |c, ev| {
        if ev == Ev::Init || ev.changed(&[1]) {
            if ev == Ev::Init {
                let p = c.port(0);
                c.e.ports[p].change_always = true; // val.changeAlways
            }
            let n = c.n(1).floor().abs();
            buffer = vec![None; if n.is_finite() { n as usize } else { 0 }];
            index = 0;
        } else if ev.changed(&[0]) {
            index += 1;
            if index >= buffer.len() {
                index = 0;
            }
            if let Some(slot) = buffer.get_mut(index) {
                *slot = Some(c.n(0));
            }
            let vals: Vec<f64> = buffer.iter().flatten().copied().collect();
            let avg = vals.iter().sum::<f64>() / vals.len() as f64;
            // `avg / divide || 1`
            c.set(2, if avg == 0.0 || avg.is_nan() { 1.0 } else { avg });
        }
    });
    op
}

// Ops.Math.Incrementor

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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Accumulator", accumulator);
    r.insert("Ops.Math.AddUp", add_up);
    r.insert("Ops.Math.Average_v2", average_v2);
    r.insert("Ops.Math.Delta", delta);
    r.insert("Ops.Math.DeltaSum", delta_sum);
    r.insert("Ops.Math.Incrementor", incrementor);
    r.insert("Ops.Math.IsNumberRising", is_number_rising);
    r.insert("Ops.Math.MaxSinceReset_v2", max_since_reset_v2);
    r.insert("Ops.Math.MinSinceReset_v2", min_since_reset_v2);
    r.insert("Ops.Math.SimpleMovingAverage", simple_moving_average);
}
