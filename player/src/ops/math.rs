//! Ops.Math.*: number mapping, rounding, clamping, arithmetic and comparisons.

use crate::engine::{Builder, Engine, Op, PortId, Value};

/// JavaScript Math.min / Math.max: NaN wins (Rust's f64::min/max ignore NaN).
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// JavaScript Math.round: halves round towards +Infinity.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// outBoolNum.set(b): b ? 1 : 0
fn bool_num(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

// Ops.Math.MapRange --------------------------------------------------------------------------------

struct MapRange {
    v: PortId,
    old_min: PortId,
    old_max: PortId,
    new_min: PortId,
    new_max: PortId,
    easing: PortId,
    clamp: PortId,
    result: PortId,
    do_clamp: bool,
    ease: u8,
}

pub fn map_range(b: &mut Builder) -> Box<dyn Op> {
    let mut op = MapRange {
        v: b.in_float("value", 0.0),
        old_min: b.in_float("old min", 0.0),
        old_max: b.in_float("old max", 1.0),
        new_min: b.in_float("new min", 0.0),
        new_max: b.in_float("new max", 1.0),
        easing: b.in_string("Easing", "Linear"),
        clamp: b.in_bool("Clamp", true),
        result: b.out_number("result"),
        do_clamp: true,
        ease: 0,
    };
    op.exec(b.e); // exec() in the constructor
    Box::new(op)
}

impl MapRange {
    fn exec(&mut self, e: &mut Engine) {
        let (n_min, n_max) = (e.num(self.new_min), e.num(self.new_max));
        let (o_min, o_max) = (e.num(self.old_min), e.num(self.old_max));
        let mut x = e.num(self.v);

        if self.do_clamp {
            if x >= js_max(o_max, o_min) {
                e.set_num(self.result, n_max);
                return;
            } else if x <= js_min(o_max, o_min) {
                e.set_num(self.result, n_min);
                return;
            }
        }

        let old_min = js_min(o_min, o_max);
        let old_max = js_max(o_min, o_max);
        let reverse_input = old_min != o_min;
        let new_min = js_min(n_min, n_max);
        let new_max = js_max(n_min, n_max);
        let reverse_output = new_min != n_min;

        let portion = if reverse_input {
            (old_max - x) * (new_max - new_min) / (old_max - old_min)
        } else {
            (x - old_min) * (new_max - new_min) / (old_max - old_min)
        };
        let r = if reverse_output { new_max - portion } else { portion + new_min };

        let out = match self.ease {
            0 => r,
            1 => {
                x = js_max(0.0, js_min(1.0, (r - n_min) / (n_max - n_min)));
                n_min + x * x * (3.0 - 2.0 * x) * (n_max - n_min)
            }
            _ => {
                x = js_max(0.0, js_min(1.0, (r - n_min) / (n_max - n_min)));
                n_min + x * x * x * (x * (x * 6.0 - 15.0) + 10.0) * (n_max - n_min)
            }
        };
        e.set_num(self.result, out);
    }
}

impl Op for MapRange {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            // only selects the curve; the next value change uses it
            self.ease = match e.get(p).as_str().as_str() {
                "Smoothstep" => 1,
                "Smootherstep" => 2,
                _ => 0,
            };
            return;
        }
        if p == self.clamp {
            self.do_clamp = e.bool(p);
        }
        self.exec(e);
    }
}

// Ops.Math.Round -----------------------------------------------------------------------------------

struct Round {
    number: PortId,
    dec_places: PortId,
    result: PortId,
    decm: f64,
}

pub fn round(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Round { number: b.in_float("number", 0.0), dec_places: b.in_float("Decimal Places", 0.0), result: b.out_number("result"), decm: 0.0 };
    op.changed(b.e, op.dec_places); // updateDecm() in the constructor
    Box::new(op)
}

impl Op for Round {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.dec_places {
            self.decm = 10f64.powf(e.num(self.dec_places));
        }
        let v = js_round(e.num(self.number) * self.decm) / self.decm;
        e.set_num(self.result, v);
    }
}

// Ops.Math.Clamp -----------------------------------------------------------------------------------

struct Clamp {
    val: PortId,
    min: PortId,
    max: PortId,
    ignore: PortId,
    result: PortId,
}

pub fn clamp(b: &mut Builder) -> Box<dyn Op> {
    // no exec() in the constructor: the result stays 0 until an input changes
    Box::new(Clamp {
        val: b.in_float("val", 0.5),
        min: b.in_float("min", 0.0),
        max: b.in_float("max", 1.0),
        ignore: b.in_bool("ignore outside values", false),
        result: b.out_number("result"),
    })
}

impl Op for Clamp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.ignore {
            return; // no onChange handler
        }
        let (v, lo, hi) = (e.num(self.val), e.num(self.min), e.num(self.max));
        if e.bool(self.ignore) && (v > hi || v < lo) {
            return;
        }
        e.set_num(self.result, js_min(js_max(v, lo), hi));
    }
}

// Ops.Math.Divide / Subtract -----------------------------------------------------------------------

struct Binary {
    a: PortId,
    b: PortId,
    out: PortId,
    f: fn(f64, f64) -> Option<f64>,
}

impl Op for Binary {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        if let Some(v) = (self.f)(e.num(self.a), e.num(self.b)) {
            e.set_num(self.out, v);
        }
    }
}

/// number1/number2 -> result; `init` runs exec() once in the constructor like the JS op.
fn binary(b: &mut Builder, names: [&str; 2], da: f64, db: f64, init: bool, f: fn(f64, f64) -> Option<f64>) -> Box<dyn Op> {
    let mut op = Binary { a: b.in_float(names[0], da), b: b.in_float(names[1], db), out: b.out_number("result"), f };
    if init {
        op.changed(b.e, 0);
    }
    Box::new(op)
}

pub fn divide(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 1.0, 2.0, true, |x, y| Some(x / y))
}

pub fn subtract(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 1.0, 1.0, true, |x, y| {
        let v = x - y;
        if v.is_nan() { None } else { Some(v) }
    })
}

// Ops.Math.Compare.GreaterThan / LessThan / Between ------------------------------------------------

pub fn greater_than(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 0.0, 0.0, false, |x, y| Some(bool_num(x > y)))
}

pub fn less_than(b: &mut Builder) -> Box<dyn Op> {
    binary(b, ["number1", "number2"], 0.0, 0.0, true, |x, y| Some(bool_num(x < y)))
}

struct Between {
    value: PortId,
    n1: PortId,
    n2: PortId,
    result: PortId,
}

pub fn between(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Between { value: b.in_float("value", 2.0), n1: b.in_float("number1", 1.0), n2: b.in_float("number2", 3.0), result: b.out_number("result") };
    op.changed(b.e, 0);
    Box::new(op)
}

impl Op for Between {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let (v, a, c) = (e.num(self.value), e.num(self.n1), e.num(self.n2));
        e.set_num(self.result, bool_num(v > js_min(a, c) && v < js_max(a, c)));
    }
}

// --- math2 ---

/// One float input -> one number output through f; `init` runs update() in the constructor.
struct Unary {
    v: PortId,
    out: PortId,
    f: fn(f64) -> f64,
}

impl Op for Unary {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = (self.f)(e.num(self.v));
        e.set_num(self.out, v);
    }
}

fn unary(b: &mut Builder, names: [&str; 2], d: f64, init: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
    let mut op = Unary { v: b.in_float(names[0], d), out: b.out_number(names[1]), f };
    if init {
        op.changed(b.e, 0);
    }
    Box::new(op)
}

pub fn one_minus(b: &mut Builder) -> Box<dyn Op> {
    unary(b, ["Value", "Result"], 0.0, true, |x| 1.0 - x)
}

pub fn flip_sign(b: &mut Builder) -> Box<dyn Op> {
    unary(b, ["Value", "Result"], 1.0, true, |x| -x)
}

pub fn floor(b: &mut Builder) -> Box<dyn Op> {
    unary(b, ["Number", "Result"], 0.0, false, f64::floor)
}

pub fn max(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Binary {
        a: b.in_float("value", 1.0),
        b: b.in_float("Maximum", 1.0),
        out: b.out_number("result"),
        f: |x, y| {
            let v = js_max(x, y);
            if v.is_nan() { None } else { Some(v) }
        },
    };
    op.changed(b.e, 0);
    Box::new(op)
}

pub fn min_v3(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Binary { a: b.in_float("Value 1", 1.0), b: b.in_float("Value 2", 2.0), out: b.out_number("result"), f: |x, y| Some(js_min(x, y)) };
    op.changed(b.e, 0);
    Box::new(op)
}

// Ops.Boolean.And / Or: no exec in the constructor

struct BoolOp {
    ins: Vec<PortId>,
    out: PortId,
    and: bool,
}

impl Op for BoolOp {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = if self.and { self.ins.iter().all(|&p| e.bool(p)) } else { self.ins.iter().any(|&p| e.bool(p)) };
        e.set_num(self.out, bool_num(v));
    }
}

pub fn bool_and(b: &mut Builder) -> Box<dyn Op> {
    let ins = (1..=2).map(|i| b.in_bool(&format!("bool {i}"), false)).collect();
    Box::new(BoolOp { ins, out: b.out_number("result"), and: true })
}

pub fn bool_or(b: &mut Builder) -> Box<dyn Op> {
    let ins = (1..=10).map(|i| b.in_bool(&format!("bool {i}"), false)).collect();
    Box::new(BoolOp { ins, out: b.out_number("result"), and: false })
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

// Ops.Value.ToggleNumber / NumberSwitchBoolean (old ops): bool ? a : b, no exec in the constructor

struct SwitchNumber {
    cond: PortId,
    on_true: PortId,
    on_false: PortId,
    out: PortId,
}

impl Op for SwitchNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = if e.bool(self.cond) { e.num(self.on_true) } else { e.num(self.on_false) };
        e.set_num(self.out, v);
    }
}

pub fn toggle_number(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Use Value 1", false);
    let on_false = b.in_float("Value 0", 0.0);
    let on_true = b.in_float("Value 1", 1.0);
    Box::new(SwitchNumber { cond, on_true, on_false, out: b.out_number("Out Value") })
}

pub fn number_switch_boolean(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Boolean", false);
    let on_true = b.in_float("Value true", 1.0);
    let on_false = b.in_float("Value false", 0.0);
    Box::new(SwitchNumber { cond, on_true, on_false, out: b.out_number("Result") })
}

// Ops.Color.HSBtoRGB

struct HsbToRgb {
    h: PortId,
    s: PortId,
    bri: PortId,
    out: [PortId; 3],
}

pub fn hsb_to_rgb(b: &mut Builder) -> Box<dyn Op> {
    let mut op = HsbToRgb {
        h: b.in_float("Hue", 0.0),
        s: b.in_float("Saturation", 1.0),
        bri: b.in_float("Brightness", 1.0),
        out: [b.out_number("R"), b.out_number("G"), b.out_number("B")],
    };
    op.changed(b.e, 0);
    Box::new(op)
}

impl Op for HsbToRgb {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let h = e.num(self.h);
        let hue = h - h.floor();
        let sat = e.num(self.s).clamp(0.0, 1.0);
        let bri = e.num(self.bri);
        let sector = hue * 6.0;
        let index = sector.floor();
        let fr = sector - index;
        let p = bri * (1.0 - sat);
        let q = bri * (1.0 - fr * sat);
        let t = bri * (1.0 - (1.0 - fr) * sat);
        let rgb = match index as i64 {
            1 => [q, bri, p],
            2 => [p, bri, t],
            3 => [p, q, bri],
            4 => [t, p, bri],
            5 => [bri, p, q],
            _ => [bri, t, p],
        };
        for (o, v) in self.out.iter().zip(rgb) {
            e.set_num(*o, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_round_matches_math_round() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-2.6), -3.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
        assert_eq!(js_round(1.234 * 100.0) / 100.0, 1.23);
    }
}

// Ops.Math.Math ------------------------------------------------------------------------------------

struct MathOp {
    n0: PortId,
    n1: PortId,
    mode: PortId,
    out: PortId,
    f: fn(f64, f64) -> f64,
}

pub fn math(b: &mut Builder) -> Box<dyn Op> {
    let mut op = MathOp {
        n0: b.in_float("number 0", 0.0),
        n1: b.in_float("number 1", 0.0),
        mode: b.in_string("math mode", "+"),
        out: b.out_number("result"),
        f: |a, b| a + b,
    };
    op.on_filter_change(b.e);
    Box::new(op)
}

impl MathOp {
    /// onFilterChange: unknown modes keep the previous function
    fn on_filter_change(&mut self, e: &mut Engine) {
        self.f = match e.get(self.mode).as_str().as_str() {
            "+" => |a, b| a + b,
            "-" => |a, b| a - b,
            "*" => |a, b| a * b,
            "/" => |a, b| a / b,
            "%" => |a, b| a % b, // Rust's % on f64 is fmod, like JavaScript's
            "min" => js_min,
            "max" => js_max,
            _ => self.f,
        };
        self.update(e);
    }
    fn update(&mut self, e: &mut Engine) {
        let v = (self.f)(e.num(self.n0), e.num(self.n1));
        e.set_num(self.out, v);
    }
}

impl Op for MathOp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode { self.on_filter_change(e) } else { self.update(e) }
    }
}
