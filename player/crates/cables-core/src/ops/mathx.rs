//! Small ops written against one generic op type (`func`): the ports are listed in creation order
//! and one closure handles every event (value change, trigger, link change, load). Used for the many
//! Ops.Math.* (and other) ops whose JavaScript is a few lines of arithmetic.

use crate::engine::{Builder, Engine, Op, PortId, Value, MAX_TRIES};
use std::rc::Rc;

/// A port, in the op's creation order.
pub enum P {
    /// inFloat / inInt / inFloatSlider
    F(&'static str, f64),
    /// inBool
    B(&'static str, bool),
    /// inString / inSwitch / inDropDown
    S(&'static str, &'static str),
    /// inArray
    A(&'static str),
    /// inObject
    O(&'static str),
    /// inTrigger / inTriggerButton
    T(&'static str),
    /// outNumber (start value)
    ON(&'static str, f64),
    /// outTrigger
    OT(&'static str),
    /// outArray
    OA(&'static str),
    /// outObject
    OO(&'static str),
    /// outString
    OS(&'static str),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ev {
    /// the constructor calls the update function
    Init,
    Change(usize),
    Trigger(usize),
    Link(usize),
    Loaded,
}

impl Ev {
    /// a value change of one of `ports`
    pub fn changed(self, ports: &[usize]) -> bool {
        matches!(self, Ev::Change(i) if ports.contains(&i))
    }
}

/// Access to the op's ports by index.
pub struct Cx<'a> {
    pub e: &'a mut Engine,
    p: &'a [PortId],
}

impl Cx<'_> {
    pub fn n(&self, i: usize) -> f64 {
        self.e.num(self.p[i])
    }
    pub fn b(&self, i: usize) -> bool {
        self.e.get(self.p[i]).truthy()
    }
    pub fn s(&self, i: usize) -> String {
        self.e.get(self.p[i]).as_str()
    }
    /// Engine::limit
    pub fn limit(&mut self, what: &'static str, n: f64, max: f64) -> f64 {
        self.e.limit(what, n, max)
    }
    pub fn v(&self, i: usize) -> Value {
        self.e.get(self.p[i]).clone()
    }
    pub fn arr(&self, i: usize) -> Option<Rc<Vec<f64>>> {
        match self.e.get(self.p[i]) {
            Value::Arr(a) => Some(a.clone()),
            _ => None,
        }
    }
    pub fn set(&mut self, i: usize, v: f64) {
        self.e.set_num(self.p[i], v);
    }
    pub fn set_bool(&mut self, i: usize, v: bool) {
        self.e.set_num(self.p[i], if v { 1.0 } else { 0.0 });
    }
    pub fn setv(&mut self, i: usize, v: Value) {
        self.e.set(self.p[i], v);
    }
    pub fn set_arr(&mut self, i: usize, v: Vec<f64>) {
        self.e.set(self.p[i], Value::Arr(Rc::new(v)));
    }
    pub fn trig(&mut self, i: usize) {
        self.e.trigger(self.p[i]);
    }
    pub fn linked(&self, i: usize) -> bool {
        self.e.is_linked(self.p[i])
    }
    pub fn port(&self, i: usize) -> PortId {
        self.p[i]
    }
}

type Handler = Box<dyn FnMut(&mut Cx, Ev)>;

struct Func {
    p: Vec<PortId>,
    f: Handler,
}

impl Func {
    fn run(&mut self, e: &mut Engine, ev: Ev) {
        let mut cx = Cx { e, p: &self.p };
        (self.f)(&mut cx, ev);
    }
    fn index(&self, port: PortId) -> Option<usize> {
        self.p.iter().position(|q| *q == port)
    }
}

impl Op for Func {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.index(p) {
            self.run(e, Ev::Change(i));
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.index(p) {
            self.run(e, Ev::Trigger(i));
        }
    }
    fn link_changed(&mut self, e: &mut Engine, p: PortId) {
        if let Some(i) = self.index(p) {
            self.run(e, Ev::Link(i));
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.run(e, Ev::Loaded);
    }
}

fn make(b: &mut Builder, ports: &[P]) -> Vec<PortId> {
    ports
        .iter()
        .map(|p| match *p {
            P::F(n, d) => b.in_float(n, d),
            P::B(n, d) => b.in_bool(n, d),
            P::S(n, d) => b.in_string(n, d),
            P::A(n) => b.in_array(n),
            P::O(n) => b.in_object(n),
            P::T(n) => b.in_trigger(n),
            P::ON(n, d) => {
                let o = b.out_number(n);
                b.e.set_num(o, d);
                o
            }
            P::OT(n) => b.out_trigger(n),
            P::OA(n) => b.out_array(n),
            P::OO(n) => b.out_object(n),
            P::OS(n) => b.out_string(n),
        })
        .collect()
}

/// An op from a port list and its event handler; `init` runs the handler with Ev::Init in the constructor.
pub fn func(b: &mut Builder, ports: &[P], init: bool, f: impl FnMut(&mut Cx, Ev) + 'static) -> Box<dyn Op> {
    let p = make(b, ports);
    let mut op = Func { p, f: Box::new(f) };
    if init {
        op.run(b.e, Ev::Init);
    }
    Box::new(op)
}

/// Float32Array store
pub fn r32(x: f64) -> f64 {
    x as f32 as f64
}

/// JavaScript ToInt32 (for `x & 1`)
pub fn to_int32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    (x.trunc().rem_euclid(4294967296.0) as u64 as u32) as i32
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
/// Math.round
fn js_round(x: f64) -> f64 {
    if !x.is_finite() { x } else { (x + 0.5).floor() }
}
/// Math.sign
fn js_sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { x } else { x.signum() }
}
const DEG2RAD: f64 = std::f64::consts::PI / 180.0;
const PI: f64 = std::f64::consts::PI;

use P::*;

/// one input, one output: result = f(x), NaN -> 0 when `nan0`
fn unary(b: &mut Builder, i: &'static str, o: &'static str, nan0: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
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
    unary(b, "Number", "Result", false, f64::ceil)
}
pub fn exp(b: &mut Builder) -> Box<dyn Op> {
    unary(b, "number", "result", true, f64::exp)
}
pub fn log(b: &mut Builder) -> Box<dyn Op> {
    unary(b, "number", "result", true, f64::ln)
}
pub fn sqrt(b: &mut Builder) -> Box<dyn Op> {
    unary(b, "number", "result", true, f64::sqrt)
}
pub fn fract(b: &mut Builder) -> Box<dyn Op> {
    unary(b, "Value", "Result", false, |v| v - v.floor())
}
pub fn degrees(b: &mut Builder) -> Box<dyn Op> {
    unary(b, "Radians", "Result", false, |v| v * 180.0 / PI)
}
pub fn radians(b: &mut Builder) -> Box<dyn Op> {
    unary(b, "Degrees", "Result", false, |v| v * PI / 180.0)
}

pub fn pi(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Multiply amount", 1.0), ON("Pi", PI)], false, |c, ev| {
        if ev.changed(&[0]) {
            let v = PI * c.n(0);
            c.set(1, v);
        }
    })
}

pub fn number_divisible(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), F("Divisor", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = c.n(0) % c.n(1) == 0.0;
            c.set_bool(2, r);
        }
    })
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

pub fn is_even(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("number1", 0.0), ON("result", 0.0)], true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0]) {
            let r = to_int32(c.n(0)) & 1 == 0;
            c.set_bool(1, r);
        }
    })
}

pub fn degree_to_vector(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("degree", 0.0), ON("x", 0.0), ON("y", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let rad = c.n(0) * DEG2RAD;
            c.set(1, -1.0 * rad.sin());
            c.set(2, rad.cos());
        }
    })
}

pub fn atan2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Phase", 0.0), F("Frequency", 1.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let r = c.n(3) * c.n(0).atan2(c.n(1)) + c.n(2);
            c.set(4, r);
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

pub fn interpolate(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value 1", 0.0), F("Value 2", 0.0), F("Percentage", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let r = (c.n(1) - c.n(0)) * c.n(2) + c.n(0);
            c.set(3, r);
        }
    })
}

pub fn greater_or_equals(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[ON("result", 0.0), F("number1", 0.0), F("number2", 0.0)], false, |c, ev| {
        if matches!(ev, Ev::Change(1 | 2) | Ev::Link(1 | 2)) {
            let r = c.n(1) >= c.n(2);
            c.set_bool(0, r);
        }
    })
}

pub fn between_equals(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value", 2.0), F("Range 1", 1.0), F("Range 2", 3.0), ON("Result", 0.0)], true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0, 1, 2]) {
            let (v, a, z) = (c.n(0), c.n(1), c.n(2));
            c.set_bool(3, v >= js_min(a, z) && v <= js_max(a, z));
        }
    })
}

pub fn index_fraction(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.5), F("Index", 0.0), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let (val, idx) = (c.n(0), c.n(1));
            let r = if idx < val.floor() { 1.0 } else if idx > val.ceil() { 0.0 } else { val - val.floor() };
            c.set(2, r);
        }
    })
}

pub fn vector_length(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Z", 0.0), ON("Length", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let [x, y, z] = [0, 1, 2].map(|i| r32(c.n(i)));
            c.set(3, (x * x + y * y + z * z).sqrt());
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

pub fn distance_2d(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("x1", 0.0), F("y1", 0.0), F("x2", 0.0), F("y2", 0.0), ON("distance", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let (xd, yd) = (c.n(2) - c.n(0), c.n(3) - c.n(1));
            c.set(4, (xd * xd + yd * yd).sqrt());
        }
    })
}

/// vec3.normalize on a Float32Array
fn normalize32(v: [f64; 3]) -> [f64; 3] {
    let v = v.map(r32);
    let mut len = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len > 0.0 {
        len = 1.0 / len.sqrt();
    }
    v.map(|x| r32(x * len))
}

pub fn normalize(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("X", 0.0), F("Y", 0.0), F("Z", 0.0), ON("Result X", 0.0), ON("Result Y", 0.0), ON("Result Z", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let v = normalize32([c.n(0), c.n(1), c.n(2)]);
            for k in 0..3 {
                c.set(3 + k, v[k]);
            }
        }
    })
}

pub fn circle_coordinates(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Position", 0.0), F("Radius", 1.0), F("Offset", 0.0), F("Speed", 1.0), ON("X", 0.0), ON("Y", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let r = c.n(1);
            let a = (360.0 * (c.n(0) * c.n(3) + c.n(2))) * DEG2RAD;
            c.set(4, a.sin() * r);
            c.set(5, a.cos() * r);
        }
    })
}

pub fn angle_between_points(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Point 1 X", 0.0), F("Point 1 Y", 0.0), F("Point 2 X", 0.0), F("Point 2 Y", 0.0), ON("Angle", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2, 3]) {
            let theta = (c.n(1) - c.n(3)).atan2(c.n(0) - c.n(2));
            c.set(4, theta * 180.0 / PI * -1.0);
        }
    })
}

pub fn point_in_rectangle_2d(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("x", 0.0), F("y", 0.0), F("rect top", 0.0), F("rect left", 0.0), F("rect right", 0.0), F("rect bottom", 0.0), ON("Result", 0.0), ON("Pos x", 0.0), ON("Pos y", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let (x, y, top, left, right, bottom) = (c.n(0), c.n(1), c.n(2), c.n(3), c.n(4), c.n(5));
            let is_in = x > left && x < right && y > top && y < bottom;
            c.set(7, js_max(0.0, js_min(1.0, (x - left) / (right - left))));
            c.set(8, js_max(0.0, js_min(1.0, (y - top) / (bottom - top))));
            c.set_bool(6, is_in);
        }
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

pub fn sign(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value", 0.0), B("Remove zero", false), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let val = c.n(0) * 999.0;
            let d = if !c.b(1) { js_round(js_max(js_min(val, 1.0), -1.0)) } else if val < 0.0 { -1.0 } else { 1.0 };
            c.set(2, d);
        }
    })
}

/// Tangent / Cosine: amplitude * f(value * frequency + phase); "asine" switches to the inverse
fn trig_op(b: &mut Builder, f: fn(f64) -> f64, inv: fn(f64) -> f64, recalc: &'static [usize]) -> Box<dyn Op> {
    let mut calc = f;
    let ports = [F("Value", 0.0), F("Phase", 0.0), F("Frequency", 1.0), F("Amplitude", 1.0), B("asine", false), ON("Result", 0.0)];
    func(b, &ports, false, move |c, ev| {
        if ev.changed(&[4]) {
            calc = if c.b(4) { inv } else { f };
        } else if ev.changed(recalc) {
            let r = c.n(3) * calc(c.n(0) * c.n(2) + c.n(1));
            c.set(5, r);
        }
    })
}

pub fn tangent(b: &mut Builder) -> Box<dyn Op> {
    trig_op(b, f64::tan, f64::atan, &[0])
}
pub fn cosine(b: &mut Builder) -> Box<dyn Op> {
    trig_op(b, f64::cos, f64::acos, &[0, 1, 2, 3])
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

pub fn butterfly_curve_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Value", 0.0), F("Wave Amount", 2.0), F("Wave Frequency", 4.0), F("Power", 1.0), ON("X", 0.0), ON("Y", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0, 1, 2, 3]) {
            let t = c.n(0);
            let mut r = t.cos().exp() - c.n(1) * (c.n(2) * t).cos() - (t / 12.0).sin().powf(5.0);
            r = js_sign(r) * r.abs().powf(c.n(3));
            c.set(4, t.sin() * r);
            c.set(5, t.cos() * r);
        }
    })
}

pub fn compare_numbers(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Value in", 0.0), S("Comparison mode", ">"), F("Condition value", 1.0), F("Max", 1.0), ON("Result", 0.0)];
    let mut mode = String::from(">");
    func(b, &ports, true, move |c, ev| {
        if ev == Ev::Init || ev.changed(&[1]) {
            let m = c.s(1);
            if [">", "<", ">=", "<=", "==", "!=", "><", ">=<"].contains(&m.as_str()) {
                mode = m;
            }
        } else if !ev.changed(&[0, 2, 3]) {
            return;
        }
        let (a, x, y) = (c.n(0), c.n(2), c.n(3));
        let r = match mode.as_str() {
            ">" => a > x,
            "<" => a < x,
            ">=" => a >= x,
            "<=" => a <= x,
            "==" => a == x,
            "!=" => a != x,
            "><" => a > js_min(x, y) && a < js_max(x, y),
            _ => a >= js_min(x, y) && a <= js_max(x, y),
        };
        c.set_bool(4, r);
    })
}

pub fn if_between_then(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("exe"), F("number", 0.0), F("min", 0.0), F("max", 1.0), OT("then"), OT("else"), ON("bs between", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let n = c.n(1);
            let between = n >= c.n(2) && n < c.n(3);
            c.set_bool(6, between);
            c.trig(if between { 4 } else { 5 });
        }
    })
}

pub fn cross(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Exec"), F("X1", 0.0), F("Y1", 0.0), F("Z1", 0.0), F("X2", 0.0), F("Y2", 0.0), F("Z2", 0.0), OT("Next"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let a = [1, 2, 3].map(|i| r32(c.n(i)));
            let v = [4, 5, 6].map(|i| r32(c.n(i)));
            let r = [a[1] * v[2] - a[2] * v[1], a[2] * v[0] - a[0] * v[2], a[0] * v[1] - a[1] * v[0]].map(r32);
            for k in 0..3 {
                c.set(8 + k, r[k]);
            }
            c.trig(7);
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

pub fn distance_3d_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Calc"), F("x1", 0.0), F("y1", 0.0), F("z1", 0.0), F("x2", 0.0), F("y2", 0.0), F("z2", 0.0), OT("Next"), ON("distance", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let (xd, yd, zd) = (c.n(4) - c.n(1), c.n(5) - c.n(2), c.n(6) - c.n(3));
            c.set(8, (xd * xd + yd * yd + zd * zd).sqrt());
            c.trig(7);
        }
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

pub fn mul_matrix_xyz(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Update"), F("X", 0.0), F("Y", 0.0), F("Z", 0.0), A("Matrix"), OT("Next"), ON("Result X", 0.0), ON("Result Y", 0.0), ON("Result Z", 0.0)];
    func(b, &ports, false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(m) = c.arr(4) else { return };
        let at = |i: usize| m.get(i).copied().unwrap_or(f64::NAN);
        let [x, y, z] = [1, 2, 3].map(|i| r32(c.n(i)));
        let mut w = at(3) * x + at(7) * y + at(11) * z + at(15);
        if w == 0.0 || w.is_nan() {
            w = 1.0;
        }
        let r = [
            (at(0) * x + at(4) * y + at(8) * z + at(12)) / w,
            (at(1) * x + at(5) * y + at(9) * z + at(13)) / w,
            (at(2) * x + at(6) * y + at(10) * z + at(14)) / w,
        ];
        for k in 0..3 {
            c.set(6 + k, r32(r[k]));
        }
        c.trig(5);
    })
}

pub fn random_counter_v4(b: &mut Builder) -> Box<dyn Op> {
    let mut v = 0.0;
    func(b, &[T("Count"), F("Step Min", 0.5), F("Step Max", 1.0), ON("Result", 0.0)], false, move |c, ev| {
        if ev == Ev::Trigger(0) {
            c.e.random_seed = 0.0;
            let r = c.e.seeded_random() * (c.n(2) - c.n(1)) + c.n(1);
            if c.e.seeded_random() > 0.5 { v += r } else { v -= r }
            c.set(3, v);
        }
    })
}

/// quat.rotationTo(up, n) then mat4.fromQuat, all on Float32Arrays
fn rotation_from_normal_matrix(n: [f64; 3]) -> Vec<f64> {
    let b = normalize32(n);
    let a = [0.0, 1.0, 0.0];
    let cross = |u: [f64; 3], v: [f64; 3]| [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].map(r32);
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let q: [f64; 4] = if dot < -0.999999 {
        let mut t = cross([1.0, 0.0, 0.0], a);
        if (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt() < 0.000001 {
            t = cross([0.0, 1.0, 0.0], a);
        }
        let t = normalize32(t);
        let s = (PI * 0.5).sin();
        [s * t[0], s * t[1], s * t[2], (PI * 0.5).cos()].map(r32)
    } else if dot > 0.999999 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        let t = cross(a, b);
        let q = [t[0], t[1], t[2], r32(1.0 + dot)];
        let mut len = q.iter().map(|x| x * x).sum::<f64>();
        if len > 0.0 {
            len = 1.0 / len.sqrt();
        }
        q.map(|x| r32(x * len))
    };
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, yx, yy, zx, zy, zz, wx, wy, wz) = (x * x2, y * x2, y * y2, z * x2, z * y2, z * z2, w * x2, w * y2, w * z2);
    [1.0 - yy - zz, yx + wz, zx - wy, 0.0, yx - wz, 1.0 - xx - zz, zy + wx, 0.0, zx + wy, zy - wx, 1.0 - xx - yy, 0.0, 0.0, 0.0, 0.0, 1.0].map(r32).to_vec()
}

const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub fn rotation_from_normal(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Normal X", 0.0), F("Normal Y", 0.0), F("Normal Z", 0.0), T("recalculate"), OA("RotationMatrix")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(4, IDENTITY.to_vec()),
        Ev::Trigger(3) => {
            let m = rotation_from_normal_matrix([c.n(0), c.n(1), c.n(2)]);
            c.set_arr(4, IDENTITY.to_vec());
            c.set_arr(4, m);
        }
        _ => {}
    })
}

pub fn schlick_bias(b: &mut Builder) -> Box<dyn Op> {
    let bias = |x: f64, b: f64| x / ((1.0 / b - 2.0) * (1.0 - x) + 1.0);
    func(b, &[F("Value", 0.0), F("Gain", 0.5), F("Bias", 0.5), ON("Result", 0.0)], false, move |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let (gain, x) = (c.n(1), c.n(0));
            let r = if x < 0.5 { bias(x * 2.0, gain) / 2.0 } else { bias(x * 2.0 - 1.0, 1.0 - gain) / 2.0 + 0.5 };
            c.set(3, r);
        }
    })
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

pub fn trigger_random_number_v4(b: &mut Builder) -> Box<dyn Op> {
    let ports = [T("Generate"), F("min", 0.0), F("max", 1.0), OT("next"), ON("result", 0.0), B("Integer", false), B("No consecutive duplicates", false)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Trigger(0) | Ev::Change(5)) {
            return;
        }
        let (min, max) = (c.n(1), c.n(2));
        let rand_int = |c: &mut Cx| (c.e.random.next() * (max - min + 1.0) + min).floor();
        let mut r = c.e.random.next() * (max - min) + min;
        if c.b(5) {
            r = rand_int(c);
        }
        if min != max && max > min {
            for _ in 0..MAX_TRIES {
                if !(c.b(6) && r == c.n(4)) {
                    break;
                }
                r = rand_int(c);
            }
        }
        c.set(4, r);
        c.trig(3);
    })
}

pub fn mercator_coord(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Latitude", 0.0), F("Longitude", 0.0), F("MapWidth", 1.0), ON("X", 0.0), ON("Y", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let w = c.n(2);
            let x = (c.n(1) + 180.0) * (w / 360.0);
            let lat = c.n(0) * PI / 180.0;
            let merc = (PI / 4.0 + lat / 2.0).tan().ln();
            let y = 0.5 - w * merc / (2.0 * PI);
            c.set(3, x);
            c.set(4, 0.0 - y);
        }
    })
}

pub fn map_geo_coords_spherical(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Coordinates"), F("Radius", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let Some(a) = c.arr(0) else { return c.setv(2, Value::None) };
        let r = c.n(1);
        let mut out = Vec::with_capacity(a.len() / 2 * 3);
        for p in a.chunks(2) {
            let (lat, lon) = (p[0], p.get(1).copied().unwrap_or(f64::NAN));
            let (phi, theta) = ((90.0 - lat) * (PI / 180.0), (lon + 180.0) * (PI / 180.0));
            out.extend([-(r * phi.sin() * theta.cos()), r * phi.cos(), r * phi.sin() * theta.sin()]);
        }
        c.set_arr(2, out);
    })
}
