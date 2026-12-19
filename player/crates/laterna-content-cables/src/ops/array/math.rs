//! Ops.Array.Math.* and the element-wise Ops.Array.* arithmetic and logic ops.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::{groups, nums, set_array_twice};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max_signed_zero, js_min, js_min_signed_zero};
use std::rc::Rc;

// Ops.Array.ArrayMathArray (legacy) -------------------------------------------------------------

struct ArrayMathArray {
    a: PortId,
    b: PortId,
    func: PortId,
    out: PortId,
    out_length: PortId,
    /// index into ["+", "-", "*", "/", "%", "min", "max"]; kept when the switch holds an unknown value
    mode: u8,
}

pub fn array_math_array(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayMathArray {
        a: b.in_array("array 0"),
        b: b.in_array("array 1"),
        func: b.in_string("Math function", "+"),
        out: b.out_array("Array result"),
        out_length: b.out_number("Array length"),
        mode: 0,
    };
    op.update(b.e);
    Box::new(op)
}

impl ArrayMathArray {
    fn update(&mut self, e: &mut Engine) {
        // JS empties its result array in place first (l.length = 0), also when nothing is set
        // below; that aliasing is not modelled (downstream ops keep the last array they got).
        let (a, b) = match (e.get(self.a), e.get(self.b)) {
            (Value::Arr(a), Value::Arr(b)) => (a.clone(), b.clone()),
            (Value::None, _) | (_, Value::None) => {
                e.set_num(self.out_length, 0.0);
                return;
            }
            _ => return, // string arrays (StrArray): not supported
        };
        if a.len() != b.len() {
            return; // ui error "Arrays do not have the same length !"
        }
        let f: fn(f64, f64) -> f64 = match self.mode {
            0 => |x, y| x + y,
            1 => |x, y| x - y,
            2 => |x, y| x * y,
            3 => |x, y| x / y,
            4 => |x, y| x % y,
            5 => js_min_signed_zero,
            _ => js_max_signed_zero,
        };
        let r: Vec<f64> = a.iter().zip(b.iter()).map(|(&x, &y)| f(x, y)).collect();
        let n = r.len() as f64;
        e.set(self.out, Value::None);
        e.set_num(self.out_length, n);
        e.set(self.out, Value::Arr(Rc::new(r)));
    }
}

impl Op for ArrayMathArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.func {
            let f = e.get(self.func).as_str();
            if let Some(i) = ["+", "-", "*", "/", "%", "min", "max"].iter().position(|m| *m == f) {
                self.mode = i as u8;
            }
        }
        self.update(e);
    }
}

// Ops.Array.ArrayMultiply (legacy) --------------------------------------------------------------

struct ArrayMultiply {
    arr: PortId,
    value: PortId,
    out: PortId,
}

pub fn array_multiply(b: &mut Builder) -> Box<dyn Op> {
    let op = ArrayMultiply { arr: b.in_array("In"), value: b.in_float("Value", 1.0), out: b.out_array("Result") };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    Box::new(op)
}

impl Op for ArrayMultiply {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let mul = e.num(self.value);
        set_array_twice(e, self.out, Value::Arr(Rc::new(arr.iter().map(|x| x * mul).collect())));
    }
}

// Ops.Array.ArrayMath (legacy) -----------------------------------------------------------------

struct ArrayMath {
    arr: PortId,
    num: PortId,
    func: PortId,
    out: PortId,
    out_length: PortId,
    /// index into ["+", "-", "*", "/", "%", "min", "max"]; kept when the switch holds an unknown value
    mode: u8,
}

pub fn array_math(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayMath {
        arr: b.in_array("array 0"),
        num: b.in_float("Number for math", 0.0),
        func: b.in_string("Math function", "+"),
        out: b.out_array("Array result"),
        out_length: b.out_number("Array length"),
        mode: 0,
    };
    op.update(b.e);
    Box::new(op)
}

impl ArrayMath {
    fn update(&mut self, e: &mut Engine) {
        let a = match e.get(self.arr) {
            Value::Arr(a) => a.clone(),
            Value::None => {
                e.set_num(self.out_length, 0.0);
                e.set(self.out, Value::None);
                return;
            }
            _ => return, // string arrays (StrArray): not supported
        };
        let n = e.num(self.num);
        let f: fn(f64, f64) -> f64 = match self.mode {
            0 => |x, y| x + y,
            1 => |x, y| x - y,
            2 => |x, y| x * y,
            3 => |x, y| x / y,
            4 => |x, y| x % y,
            5 => js_min_signed_zero,
            _ => js_max_signed_zero,
        };
        let r: Vec<f64> = a.iter().map(|&x| f(x, n)).collect();
        let len = r.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(r)));
        e.set_num(self.out_length, len);
    }
}

impl Op for ArrayMath {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.func {
            let f = e.get(self.func).as_str();
            if let Some(i) = ["+", "-", "*", "/", "%", "min", "max"].iter().position(|m| *m == f) {
                self.mode = i as u8;
            }
        }
        self.update(e);
    }
}

// Ops.Array.ArraySum (adds Value to every element) -----------------------------------------------

struct ArraySum {
    arr: PortId,
    value: PortId,
    out: PortId,
}

pub fn array_sum(b: &mut Builder) -> Box<dyn Op> {
    let op = ArraySum { arr: b.in_array("In"), value: b.in_float("Value", 1.0), out: b.out_array("Result") };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    Box::new(op)
}

impl Op for ArraySum {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let add = e.num(self.value);
        e.set(self.out, Value::Arr(Rc::new(arr.iter().map(|x| x + add).collect())));
    }
}

// Ops.Array.MapRangeArray ------------------------------------------------------------------------

struct MapRangeArray {
    arr: PortId,
    old_min: PortId,
    old_max: PortId,
    new_min: PortId,
    new_max: PortId,
    easing: PortId,
    result: PortId,
    ease: u8,
}

pub fn map_range_array(b: &mut Builder) -> Box<dyn Op> {
    let arr = b.in_array("array");
    // inFloat(name) followed by .set(): 0, 1, -1, 1
    let old_min = b.in_float("old min", 0.0);
    let old_max = b.in_float("old max", 1.0);
    let new_min = b.in_float("new min", -1.0);
    let new_max = b.in_float("new max", 1.0);
    let easing = b.in_string("Easing", "Linear");
    let result = b.out_array("result");
    let mut op = MapRangeArray { arr, old_min, old_max, new_min, new_max, easing, result, ease: 0 };
    op.exec(b.e);
    Box::new(op)
}

impl MapRangeArray {
    fn exec(&mut self, e: &mut Engine) {
        let a = match e.get(self.arr) {
            Value::Arr(a) if !a.is_empty() => a.clone(),
            _ => {
                e.set(self.result, Value::Arr(Rc::new(vec![])));
                return;
            }
        };
        let (o_min, o_max, n_min, n_max) = (e.num(self.old_min), e.num(self.old_max), e.num(self.new_min), e.num(self.new_max));
        let out = a.iter().map(|&x| {
            if x >= o_max.max(o_min) {
                return n_max;
            }
            if x <= o_max.min(o_min) {
                return n_min;
            }
            let (old_lo, old_hi) = (o_min.min(o_max), o_min.max(o_max));
            let (new_lo, new_hi) = (n_min.min(n_max), n_min.max(n_max));
            let portion = if old_lo != o_min { (old_hi - x) * (new_hi - new_lo) / (old_hi - old_lo) } else { (x - old_lo) * (new_hi - new_lo) / (old_hi - old_lo) };
            let r = if new_lo != n_min { new_hi - portion } else { portion + new_lo };
            match self.ease {
                1 => {
                    let t = ((r - n_min) / (n_max - n_min)).min(1.0).max(0.0);
                    n_min + t * t * (3.0 - 2.0 * t) * (n_max - n_min)
                }
                2 => {
                    let t = ((r - n_min) / (n_max - n_min)).min(1.0).max(0.0);
                    n_min + t * t * t * (t * (t * 6.0 - 15.0) + 10.0) * (n_max - n_min)
                }
                _ => r,
            }
        }).collect();
        e.set(self.result, Value::Arr(Rc::new(out)));
    }
}

impl Op for MapRangeArray {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = match e.get(self.easing).as_str().as_str() {
                "Smoothstep" => 1,
                "Smootherstep" => 2,
                _ => 0,
            };
        }
        self.exec(e);
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// In -> Result element-wise, the output starting as an empty array; `null_out`: no input sets null
fn map1(b: &mut Builder, input: &'static str, output: &'static str, null_out: bool, f: fn(f64) -> f64) -> Box<dyn Op> {
    func(b, &[A(input), OA(output)], true, move |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => match nums(c, 0) {
            Some(a) => c.set_arr(1, a.iter().map(|x| f(*x)).collect()),
            None if null_out => c.setv(1, Value::None),
            None => {}
        },
        _ => {}
    })
}

pub fn array_abs(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", false, f64::abs)
}

pub fn array_sqrt(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", false, f64::sqrt)
}

pub fn array_floor(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", true, f64::floor)
}

pub fn array_ceil(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", true, f64::ceil)
}

pub fn array_fract(b: &mut Builder) -> Box<dyn Op> {
    map1(b, "In", "Result", true, |x| x.abs() % 1.0)
}

/// Array In + Value -> Array Out element-wise (ArrayMax / ArrayMin)
fn map_value(b: &mut Builder, f: fn(f64, f64) -> f64) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Value", 1.0), OA("Array Out")], true, move |c, ev| match ev {
        Ev::Init => c.set_arr(2, vec![]),
        Ev::Change(0 | 1) => {
            if let Some(a) = nums(c, 0) {
                let v = c.n(1);
                c.set_arr(2, a.iter().map(|x| f(*x, v)).collect());
            }
        }
        _ => {}
    })
}

pub fn array_max(b: &mut Builder) -> Box<dyn Op> {
    map_value(b, js_max)
}

pub fn array_min(b: &mut Builder) -> Box<dyn Op> {
    map_value(b, js_min)
}

pub fn array_clamp(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Min", 0.0), F("Max", 1.0), OA("Array Out")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(3, vec![]),
        Ev::Change(0..=2) => {
            if let Some(a) = nums(c, 0) {
                let (lo, hi) = (c.n(1), c.n(2));
                c.set_arr(3, a.iter().map(|x| js_min(js_max(*x, lo), hi)).collect());
            }
        }
        _ => {}
    })
}

pub fn array_sum_previous(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Padding", 0.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let a = match nums(c, 0) {
            Some(a) if !a.is_empty() => a,
            _ => return c.setv(2, Value::None),
        };
        let pad = c.n(1);
        let mut out = vec![a[0]];
        for i in 1..a.len() {
            out.push(out[i - 1] + a[i] + pad);
        }
        c.set_arr(2, out);
    })
}

pub fn array_sum_up(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), ON("Sum", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let s = nums(c, 0).map_or(0.0, |a| a.iter().sum());
            c.set(1, s);
        }
    })
}

/// Array In + Value -> Array Out element-wise; `twice`: set(null) before the new array
fn map_value_named(b: &mut Builder, ports: [&'static str; 3], default: f64, twice: bool, f: fn(f64, f64) -> f64) -> Box<dyn Op> {
    func(b, &[A(ports[0]), F(ports[1], default), OA(ports[2])], true, move |c, ev| match ev {
        Ev::Init => c.set_arr(2, vec![]),
        Ev::Change(0 | 1) => {
            if let Some(a) = nums(c, 0) {
                let v = c.n(1);
                let out = a.iter().map(|x| f(*x, v)).collect();
                if twice { c.setv(2, Value::None); }
                c.set_arr(2, out);
            }
        }
        _ => {}
    })
}

pub fn array_modulo(b: &mut Builder) -> Box<dyn Op> {
    map_value_named(b, ["Array In", "Value", "Array Out"], 2.0, false, |x, m| x % m)
}

pub fn array_pow(b: &mut Builder) -> Box<dyn Op> {
    map_value_named(b, ["Array in", "Pow factor", "Array out"], 1.0, true, |x, p| x.powf(if p < 0.0 { 0.0 } else { p }))
}

pub fn array_smooth_step(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Min", 0.0), F("Max", 1.0), OA("Array out")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(3, vec![]),
        Ev::Change(0..=2) => {
            let Some(a) = nums(c, 0) else { return };
            let (lo, hi) = (c.n(1), c.n(2));
            let out = a.iter().map(|v| { let x = js_max(0.0, js_min(1.0, (v - lo) / (hi - lo))); x * x * (3.0 - 2.0 * x) }).collect();
            c.setv(3, Value::None);
            c.set_arr(3, out);
        }
        _ => {}
    })
}

pub fn array_divide(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Value", 1.0), S("Mode", "Array/x"), OA("Array Out")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(3, vec![]),
        Ev::Change(0..=2) => {
            let Some(a) = nums(c, 0) else { return };
            let d = c.n(1);
            let div = c.s(2) == "Array/x";
            c.set_arr(3, a.iter().map(|x| if div { x / d } else { d / x }).collect());
        }
        _ => {}
    })
}

pub fn array_sin(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array in"), S("Math function", "Sin"), OA("Array result"), F("Phase", 0.0), F("Frequency", 1.0), F("Amplitude", 1.0)];
    let mut cos = false;
    func(b, &ports, false, move |c, ev| {
        if ev == Ev::Change(1) {
            match c.s(1).as_str() { "Sin" => cos = false, "Cos" => cos = true, _ => {} }
        }
        if !ev.changed(&[0, 1, 3, 4, 5]) { return; }
        let Some(a) = nums(c, 0) else { return };
        let (amp, mul, pha) = (c.n(5), c.n(4), c.n(3));
        c.set_arr(2, a.iter().map(|x| amp * if cos { (x * mul + pha).cos() } else { (x * mul + pha).sin() }).collect());
    })
}

pub fn array3_sum(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array3x"), F("Add X", 0.0), F("Add Y", 0.0), F("Add Z", 0.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3]) { return; }
        match nums(c, 0) {
            Some(a) => {
                let m = [c.n(1), c.n(2), c.n(3)];
                c.set_arr(4, groups(&a, 3).flat_map(|g| [g[0] + m[0], g[1] + m[1], g[2] + m[2]]).collect());
            }
            None => c.setv(4, Value::None),
        }
    })
}

/// Ops.Array.ArrayLogic
pub fn array_logic(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), S("Comparison mode", ">"), F("Number for comparison", 0.5), F("value if true", 1.0), F("value if false", 0.0), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=4)) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(5, Value::None);
            c.set(6, 0.0);
            return;
        };
        let mode = c.s(1).to_string();
        let (cmp, t, f) = (c.n(2), c.n(3), c.n(4));
        let (op, pass) = match mode.strip_suffix("pass") {
            Some(m) => (m.to_string(), true),
            None => (mode.clone(), false),
        };
        let r: Vec<f64> = a
            .iter()
            .map(|&v| {
                let ok = match op.as_str() {
                    ">" => v > cmp,
                    "<" => v < cmp,
                    ">=" => v >= cmp,
                    "<=" => v <= cmp,
                    "==" => v == cmp,
                    "!=" => v != cmp,
                    // no matching mode: logicFunc stays undefined and the op throws; leave it empty
                    _ => return f64::NAN,
                };
                if ok { if pass { v } else { t } } else { f }
            })
            .collect();
        let l = r.len();
        c.set_arr(5, r);
        c.set(6, l as f64);
    })
}

/// Ops.Array.ArrayLogicArray: element-wise comparison of two arrays
pub fn array_logic_array(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), A("array 1"), F("value if true", 1.0), F("value if false", 0.0), S("Comparison mode", ">"), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=4)) {
            return;
        }
        let (Some(a0), Some(a1)) = (c.arr(0), c.arr(1)) else {
            c.setv(5, Value::None);
            c.set(6, 0.0);
            return;
        };
        let mode = c.s(4).to_string();
        let (t, f) = (c.n(2), c.n(3));
        let (op, pass) = match mode.strip_suffix("pass") {
            Some(m) => (m.to_string(), true),
            None => (mode.clone(), false),
        };
        let r: Vec<f64> = a0
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let cmp = a1.get(i).copied().unwrap_or(f64::NAN);
                let ok = match op.as_str() {
                    ">" => v > cmp,
                    "<" => v < cmp,
                    ">=" => v >= cmp,
                    "<=" => v <= cmp,
                    "==" => v == cmp,
                    "!=" => v != cmp,
                    _ => return f64::NAN,
                };
                if ok { if pass { v } else { t } } else { f }
            })
            .collect();
        let l = r.len() as f64;
        c.setv(5, Value::None);
        c.set_arr(5, r);
        c.set(6, l);
    })
}

/// Ops.Array.Math.ArrayMathArray: element-wise array0 (op) array1, array0's length
pub fn math_array_math_array(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("array 0"), A("array 1"), S("Math function", "+"), OA("Array result"), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let (Some(a0), Some(a1)) = (c.arr(0), c.arr(1)) else {
            c.setv(3, Value::None);
            c.set(4, 0.0);
            return;
        };
        let f = c.s(2);
        let r: Vec<f64> = a0
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let b = a1.get(i).copied().unwrap_or(f64::NAN); // undefined -> NaN
                match f.as_str() {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    "min" => if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) },
                    "max" => if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) },
                    _ => f64::NAN, // mathFunc stays the previous one in JS; only the listed values exist
                }
            })
            .collect();
        let l = r.len() as f64;
        c.set(4, l);
        c.set_arr(3, r);
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.ArrayAbs", array_abs);
    r.insert("Ops.Array.ArrayDivide", array_divide);
    r.insert("Ops.Array.ArrayLogic", array_logic);
    r.insert("Ops.Array.ArrayLogicArray", array_logic_array);
    r.insert("Ops.Array.ArrayMath", array_math);
    r.insert("Ops.Array.ArrayMathArray", array_math_array);
    r.insert("Ops.Array.ArrayMultiply", array_multiply);
    r.insert("Ops.Array.ArraySmoothStep", array_smooth_step);
    r.insert("Ops.Array.ArraySum", array_sum);
    r.insert("Ops.Array.ArraySumPrevious", array_sum_previous);
    r.insert("Ops.Array.MapRangeArray", map_range_array);
    r.insert("Ops.Array.Math.Array3Sum", array3_sum);
    r.insert("Ops.Array.Math.ArrayCeil", array_ceil);
    r.insert("Ops.Array.Math.ArrayClamp", array_clamp);
    r.insert("Ops.Array.Math.ArrayFloor", array_floor);
    r.insert("Ops.Array.Math.ArrayFract", array_fract);
    r.insert("Ops.Array.Math.ArrayMathArray", math_array_math_array);
    r.insert("Ops.Array.Math.ArrayMax", array_max);
    r.insert("Ops.Array.Math.ArrayMin", array_min);
    r.insert("Ops.Array.Math.ArrayModulo", array_modulo);
    r.insert("Ops.Array.Math.ArrayMultiply", array_multiply);
    r.insert("Ops.Array.Math.ArrayPow", array_pow);
    r.insert("Ops.Array.Math.ArraySin", array_sin);
    r.insert("Ops.Array.Math.ArraySqrt", array_sqrt);
    r.insert("Ops.Array.Math.ArraySumUp", array_sum_up);
}
