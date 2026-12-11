//! Number, math, animation and trigger-flow ops.

use crate::engine::{Builder, Engine, Op, PortId};

// Ops.Anim.Timer_v2 ------------------------------------------------------------------------------

struct TimerV2 {
    speed: PortId,
    play: PortId,
    reset: PortId,
    out: PortId,
    start: f64,
    last: Option<f64>,
    time: f64,
}

pub fn timer_v2(b: &mut Builder) -> Box<dyn Op> {
    let op = TimerV2 {
        speed: b.in_float("Speed", 1.0),
        play: b.in_bool("Play", true),
        reset: b.in_trigger("Reset"),
        out: {
            b.in_bool("Sync to timeline", false);
            b.out_number("Time")
        },
        start: b.e.now, // CABLES.Timer.play() in the constructor
        last: None,
        time: 0.0,
    };
    b.anim_frame();
    Box::new(op)
}

impl Op for TimerV2 {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.time = 0.0;
            self.last = None;
            self.start = e.now;
            e.set_num(self.out, 0.0);
        }
    }
    fn anim_frame(&mut self, e: &mut Engine, _t: f64) {
        if !e.bool(self.play) {
            return;
        }
        let timer_val = e.now - self.start;
        let Some(last) = self.last else {
            self.last = Some(timer_val);
            return;
        };
        self.time += (timer_val - last).abs() * e.num(self.speed);
        self.last = Some(timer_val);
        if self.time.is_nan() {
            self.time = 0.0;
        }
        e.set_num(self.out, self.time);
    }
}

// Ops.Math.Sum / Multiply / Sine, Ops.Number.Number ----------------------------------------------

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

fn binary(b: &mut Builder, da: f64, db: f64, f: fn(f64, f64) -> Option<f64>) -> Box<dyn Op> {
    let mut op = Binary { a: b.in_float("number1", da), b: b.in_float("number2", db), out: b.out_number("result"), f };
    op.changed(b.e, 0); // both ops call their update once in the constructor
    Box::new(op)
}

pub fn sum(b: &mut Builder) -> Box<dyn Op> {
    // if (!isNaN(v)) result.set(v || 0)
    binary(b, 0.0, 0.0, |x, y| {
        let v = x + y;
        if v.is_nan() { None } else { Some(v) }
    })
}

pub fn multiply(b: &mut Builder) -> Box<dyn Op> {
    binary(b, 1.0, 1.0, |x, y| Some(x * y))
}

struct Sine {
    value: PortId,
    phase: PortId,
    freq: PortId,
    amp: PortId,
    asine: PortId,
    out: PortId,
}

pub fn sine(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Sine {
        value: b.in_float("value", 0.0),
        phase: b.in_float("phase", 0.0),
        freq: b.in_float("frequency", 1.0),
        amp: b.in_float("amplitude", 1.0),
        asine: b.in_bool("asine", false),
        out: b.out_number("result"),
    })
}

impl Op for Sine {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.asine {
            return; // only switches the function; the next value change uses it
        }
        let x = e.num(self.value) * e.num(self.freq) + e.num(self.phase);
        let y = if e.bool(self.asine) { x.asin() } else { x.sin() };
        e.set_num(self.out, e.num(self.amp) * y);
    }
}

struct Number {
    v: PortId,
    out: PortId,
}

pub fn number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Number { v: b.in_float("value", 0.0), out: b.out_number("result") })
}

impl Op for Number {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.v);
        e.set_num(self.out, v);
    }
}

// Ops.Trigger.Sequence ---------------------------------------------------------------------------

struct Sequence {
    triggers: Vec<PortId>,
}

pub fn sequence(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    b.in_trigger("Clean up connections");
    let mut triggers = vec![];
    for i in 0..16 {
        triggers.push(b.out_trigger(&format!("trigger {}", i)));
        if i < 15 {
            b.in_trigger(&format!("exe {}", i));
        }
    }
    Box::new(Sequence { triggers })
}

impl Op for Sequence {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.ports[p].name == "Clean up connections" {
            return;
        }
        for &t in &self.triggers {
            e.trigger(t);
        }
    }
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

struct Unary {
    input: PortId,
    out: PortId,
    f: fn(f64) -> f64,
}

impl Op for Unary {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = (self.f)(e.num(self.input));
        e.set_num(self.out, v);
    }
}

pub fn abs(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Unary { input: b.in_float("number", 0.0), out: b.out_number("result"), f: f64::abs })
}

pub fn integer(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Unary { input: b.in_float("Integer", 0.0), out: b.out_number("Number out"), f: f64::floor })
}

/// Ops.Value.Number (old name of Ops.Number.Number)
pub fn value_number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Number { v: b.in_float("value", 0.0), out: b.out_number("result") })
}

pub fn not(b: &mut Builder) -> Box<dyn Op> {
    // outBoolNum: booleans as 0/1; the input has changeAlways
    Box::new(Unary { input: b.in_bool("Boolean", false), out: b.out_number("Result"), f: |v| if v != 0.0 && !v.is_nan() { 0.0 } else { 1.0 } })
}

pub fn equals(b: &mut Builder) -> Box<dyn Op> {
    let mut op = Binary { a: b.in_float("number1", 1.0), b: b.in_float("number2", 1.0), out: b.out_number("result"), f: |x, y| Some(if x == y { 1.0 } else { 0.0 }) };
    op.changed(b.e, 0);
    Box::new(op)
}

// Ops.Math.Pow -----------------------------------------------------------------------------------
// exponent.set(2) runs before onChange is assigned, so nothing is computed until a port changes.

pub fn pow(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Binary {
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

// Ops.Number.SwitchNumber -------------------------------------------------------------------------

struct SwitchNumber {
    idx: PortId,
    result: PortId,
    values: Vec<PortId>,
}

pub fn switch_number(b: &mut Builder) -> Box<dyn Op> {
    let idx = b.in_float("Index", 0.0);
    let result = b.out_number("Result");
    let values = (0..16).map(|i| b.in_float(&format!("Value {i}"), 0.0)).collect();
    Box::new(SwitchNumber { idx, result, values })
}

impl Op for SwitchNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // valuePorts[i]: only integer indices name a port
        let i = e.num(self.idx);
        if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.values.len() {
            let v = e.get(self.values[i as usize]).clone();
            e.set(self.result, v);
        }
    }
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

// Ops.Number.PreviousNumberStore -----------------------------------------------------------------

struct PreviousNumberStore {
    val: PortId,
    current: PortId,
    previous: PortId,
    old: f64,
}

pub fn previous_number_store(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Value", 0.0);
    let current = b.out_number("Current Value");
    let previous = b.out_number("Previous Value");
    Box::new(PreviousNumberStore { val, current, previous, old: 0.0 })
}

impl Op for PreviousNumberStore {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        e.set_num(self.previous, self.old);
        self.old = e.num(self.val);
        e.set_num(self.current, self.old);
    }
}
