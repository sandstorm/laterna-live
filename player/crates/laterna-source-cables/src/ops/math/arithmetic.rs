//! Ops.Math.*: arithmetic, rounding and the generic Math op.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::func;
use crate::ops::js::{js_max, js_min, js_round, round_half_up};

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
pub(crate) fn binary(b: &mut Builder, names: [&str; 2], da: f64, db: f64, init: bool, f: fn(f64, f64) -> Option<f64>) -> Box<dyn Op> {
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

/// One float input -> one number output through f; `init` runs update() in the constructor.
pub(crate) struct Unary {
    pub(crate) v: PortId,
    pub(crate) out: PortId,
    pub(crate) f: fn(f64) -> f64,
}

impl Op for Unary {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = (self.f)(e.num(self.v));
        e.set_num(self.out, v);
    }
}

pub(crate) fn unary(b: &mut Builder, names: [&str; 2], d: f64, init: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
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

// Ops.Math.Sum / Multiply / Sine, Ops.Number.Number ----------------------------------------------

pub(crate) struct CombineNumbers {
    pub(crate) a: PortId,
    pub(crate) b: PortId,
    pub(crate) out: PortId,
    pub(crate) f: fn(f64, f64) -> Option<f64>,
}

impl Op for CombineNumbers {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        if let Some(v) = (self.f)(e.num(self.a), e.num(self.b)) {
            e.set_num(self.out, v);
        }
    }
}

fn combine_numbers(b: &mut Builder, da: f64, db: f64, f: fn(f64, f64) -> Option<f64>) -> Box<dyn Op> {
    let mut op = CombineNumbers { a: b.in_float("number1", da), b: b.in_float("number2", db), out: b.out_number("result"), f };
    op.changed(b.e, 0); // both ops call their update once in the constructor
    Box::new(op)
}

pub fn sum(b: &mut Builder) -> Box<dyn Op> {
    // if (!isNaN(v)) result.set(v || 0)
    combine_numbers(b, 0.0, 0.0, |x, y| {
        let v = x + y;
        if v.is_nan() { None } else { Some(v) }
    })
}

pub fn multiply(b: &mut Builder) -> Box<dyn Op> {
    combine_numbers(b, 1.0, 1.0, |x, y| Some(x * y))
}

// Ops.Math.Modulo / Abs, Ops.Math.Compare.Equals, Ops.Number.Integer, Ops.Boolean.Not -------------

struct Modulo {
    a: PortId,
    b: PortId,
    pingpong: PortId,
    out: PortId,
}

pub fn modulo(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Modulo { a: b.in_float("number1", 1.0), b: b.in_float("number2", 2.0), pingpong: b.in_bool("pingpong", false), out: b.out_number("result") };
    op.changed(b.e, 0);
    Box::new(op)
}

impl Op for Modulo {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.pingpong {
            return; // only swaps the function (its JS onChange calls it without arguments)
        }
        let (n1, n2) = (e.num(self.a), e.num(self.b));
        let v = if e.bool(self.pingpong) {
            let cycle = 2.0 * n2;
            let i = n1 % cycle;
            if i >= n2 { cycle - i } else { i }
        } else {
            let r = ((n1 % n2) + n2) % n2;
            if r.is_nan() { 0.0 } else { r }
        };
        e.set_num(self.out, v);
    }
}

pub(crate) struct MapNumber {
    pub(crate) input: PortId,
    pub(crate) out: PortId,
    pub(crate) f: fn(f64) -> f64,
}

impl Op for MapNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = (self.f)(e.num(self.input));
        e.set_num(self.out, v);
    }
}

pub fn abs(b: &mut Builder) -> Box<dyn Op> {
    Box::new(MapNumber { input: b.in_float("number", 0.0), out: b.out_number("result"), f: f64::abs })
}

// Ops.Math.Pow -----------------------------------------------------------------------------------
// exponent.set(2) runs before onChange is assigned, so nothing is computed until a port changes.

pub fn pow(b: &mut Builder) -> Box<dyn Op> {
    Box::new(CombineNumbers {
        a: b.in_float("Base", 0.0),
        b: b.in_float("Exponent", 2.0),
        out: b.out_number("Result"),
        f: |x, y| {
            // JS Math.pow(±1, NaN) is NaN, Rust's powf gives 1
            let r = if y.is_nan() { f64::NAN } else { x.powf(y) };
            Some(if r.is_nan() { 0.0 } else { r })
        },
    })
}

// Ops.Math.Multiply3Numbers ----------------------------------------------------------------------

struct Multiply3Numbers {
    rgb: [PortId; 3],
    mul: PortId,
    out: [PortId; 3],
}

pub fn multiply_3_numbers(b: &mut Builder) -> Box<dyn Op> {
    let rgb = [b.in_float("R", 0.0), b.in_float("G", 0.0), b.in_float("B", 0.0)];
    let mul = b.in_float("Multiply", 1.0);
    let out = [b.out_number("ResultR"), b.out_number("ResultG"), b.out_number("ResultB")];
    Box::new(Multiply3Numbers { rgb, mul, out })
}

impl Op for Multiply3Numbers {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let m = e.num(self.mul);
        for k in 0..3 {
            let v = e.num(self.rgb[k]) * m;
            e.set(self.out[k], crate::engine::Value::Num(v));
        }
    }
}

/// one input, one output: result = f(x), NaN -> 0 when `nan0`
pub(crate) fn func_unary(b: &mut Builder, i: &'static str, o: &'static str, nan0: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
    func(b, &[F(i, 0.0), ON(o, 0.0)], false, move |c, ev| {
        if ev.changed(&[0]) {
            let mut r = f(c.n(0));
            if nan0 && r.is_nan() {
                r = 0.0;
            }
            c.set(1, r);
        }
    })
}

pub fn ceil(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Number", "Result", false, f64::ceil)
}

pub fn exp(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "number", "result", true, f64::exp)
}

pub fn log(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "number", "result", true, f64::ln)
}

pub fn sqrt(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "number", "result", true, f64::sqrt)
}

pub fn fract(b: &mut Builder) -> Box<dyn Op> {
    func_unary(b, "Value", "Result", false, |v| v - v.floor())
}

pub fn number_divisible(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), F("Divisor", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = c.n(0) % c.n(1) == 0.0;
            c.set_bool(2, r);
        }
    })
}

pub fn difference(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number A", 0.0), F("Number B", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = (c.n(0) - c.n(1)).abs();
            c.set(2, r);
        }
    })
}

pub fn sign(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value", 0.0), B("Remove zero", false), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let val = c.n(0) * 999.0;
            let d = if !c.b(1) { round_half_up(js_max(js_min(val, 1.0), -1.0)) } else if val < 0.0 { -1.0 } else { 1.0 };
            c.set(2, d);
        }
    })
}

pub fn round_even_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), S("Mode", "Ceil"), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let n = c.n(0) / 2.0;
            let r = 2.0 * if c.s(1) == "Floor" { n.floor() } else { n.ceil() };
            c.set(2, r);
        }
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Math.Abs", abs);
    r.insert("Ops.Math.Ceil", ceil);
    r.insert("Ops.Math.Difference", difference);
    r.insert("Ops.Math.Divide", divide);
    r.insert("Ops.Math.Exp", exp);
    r.insert("Ops.Math.FlipSign", flip_sign);
    r.insert("Ops.Math.Floor", floor);
    r.insert("Ops.Math.Fract", fract);
    r.insert("Ops.Math.Log", log);
    r.insert("Ops.Math.Math", math);
    r.insert("Ops.Math.Max", max);
    r.insert("Ops.Math.Min_v3", min_v3);
    r.insert("Ops.Math.Modulo", modulo);
    r.insert("Ops.Math.Multiply", multiply);
    r.insert("Ops.Math.Multiply3Numbers", multiply_3_numbers);
    r.insert("Ops.Math.NumberDivisible", number_divisible);
    r.insert("Ops.Math.OneMinus", one_minus);
    r.insert("Ops.Math.Pow", pow);
    r.insert("Ops.Math.Round", round);
    r.insert("Ops.Math.RoundEven_v2", round_even_v2);
    r.insert("Ops.Math.Sign", sign);
    r.insert("Ops.Math.Sqrt", sqrt);
    r.insert("Ops.Math.Subtract", subtract);
    r.insert("Ops.Math.Sum", sum);
}
