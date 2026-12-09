//! Ops.Math.*: number mapping, rounding, clamping, arithmetic and comparisons.

use crate::engine::{Builder, Engine, Op, PortId};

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
