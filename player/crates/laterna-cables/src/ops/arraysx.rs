//! Ops.Array.* on the generic op type (mathx::func). Number arrays are `Value::Arr`; a JavaScript
//! array hole (an index written past the end) becomes NaN, which is what arithmetic on `undefined` gives.

use std::rc::Rc;

use super::arrays::StrArray;
use super::mathx::{func, Cx, Ev, P::*};
use crate::engine::{Builder, Op, Value, MAX_ELEMENTS};

/// the number array on port `i` (string arrays as JavaScript Number(s))
fn nums(c: &Cx, i: usize) -> Option<Rc<Vec<f64>>> {
    match c.v(i) {
        Value::Arr(a) => Some(a),
        Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| Rc::new(s.0.iter().map(|x| Value::Str(x.as_str().into()).num()).collect())),
        _ => None,
    }
}

/// `arr[i] = v` on a JavaScript array: grows with holes (NaN here); negative / NaN indices are no elements
fn js_store(a: &mut Vec<f64>, i: f64, v: f64) {
    if !(i >= 0.0) || i.fract() != 0.0 || i >= MAX_ELEMENTS {
        return;
    }
    let i = i as usize;
    if i >= a.len() {
        a.resize(i + 1, f64::NAN);
    }
    a[i] = v;
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}
fn js_round(x: f64) -> f64 {
    if !x.is_finite() { x } else { (x + 0.5).floor() }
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

pub fn empty_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[OA("Result")], true, |c, ev| {
        if ev == Ev::Init {
            c.set_arr(0, vec![]);
        }
    })
}

pub fn array_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), A("Array"), OT("Trigger out"), OA("Result")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = c.v(1);
            c.setv(3, v);
            c.trig(2);
        }
    })
}

pub fn copy_array_simple(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Input"), OA("Result")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => {
            let v = c.v(0);
            if v.truthy() {
                c.setv(1, v);
            }
        }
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

pub fn array_reverse(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Input"), B("Active", true), OA("Result")], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            if let Some(a) = nums(c, 0) {
                let mut v = a.to_vec();
                if c.b(1) {
                    v.reverse();
                }
                c.set_arr(2, v);
            }
        }
    })
}

pub fn flatten_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Result")], false, |c, ev| {
        if ev.changed(&[0]) {
            c.setv(1, Value::None);
            if let Some(a) = nums(c, 0) {
                c.set_arr(1, a.to_vec());
            }
        }
    })
}

pub fn array_contains_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("SearchValue", 0.0), ON("Found", 0.0), ON("Index", -1.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let v = c.n(1);
        let idx = match c.v(0) {
            Value::Arr(a) => a.iter().position(|x| *x == v).map_or(-1.0, |i| i as f64),
            Value::Obj(_) => -1.0, // strings never === a number
            _ => return,
        };
        c.set(3, idx);
        c.set_bool(2, idx > -1.0);
    })
}

pub fn array_remove_falsy(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), B("Remove Falsy", true), OA("Result Array")], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let a = nums(c, 0).unwrap_or_default();
            let rm = c.b(1);
            c.set_arr(2, a.iter().copied().filter(|x| !rm || (*x != 0.0 && !x.is_nan())).collect());
        }
    })
}

pub fn filter_valid_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), B("Invalid when length is 0", true), OA("Last Valid Array"), ON("Is Valid", 0.0)], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let v = c.v(0);
            let ok = match &v {
                Value::Arr(a) => !a.is_empty(),
                Value::Obj(o) => o.downcast_ref::<StrArray>().is_some_and(|s| !s.0.is_empty()),
                _ => false,
            };
            if ok {
                c.setv(2, v);
            }
            c.set_bool(3, ok);
        }
    })
}

pub fn array_iterator_numbers(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), A("array"), OT("trigger"), ON("index", 0.0), ON("value", 0.0)], true, |c, ev| match ev {
        Ev::Init => {
            let p = c.port(4);
            c.e.ports[p].change_always = true;
        }
        Ev::Trigger(0) => {
            let Some(a) = nums(c, 1) else { return };
            for (i, v) in a.iter().enumerate() {
                c.set(3, i as f64);
                c.set(4, *v);
                c.trig(2);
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

pub fn set_number_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), A("array"), F("index", 0.0), F("value", 0.0), OT("Next"), OA("values")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(a) = nums(c, 1) else { return c.setv(5, Value::None) };
        let mut v = a.to_vec();
        js_store(&mut v, c.n(2).floor(), c.n(3));
        c.set_arr(5, v);
        c.trig(4);
    })
}

pub fn set_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), A("array"), F("index", 0.0), F("Value 1", 0.0), F("Value 2", 0.0), F("Value 3", 0.0), OA("values")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(a) = nums(c, 1) else { return };
        let mut v = a.to_vec();
        let idx = 3.0 * c.n(2).floor().abs();
        for k in 0..3 {
            js_store(&mut v, idx + k as f64, c.n(3 + k));
        }
        c.setv(6, Value::None);
        c.set_arr(6, v);
    })
}

pub fn array3_to_2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array3x"), OA("Array2x")], false, |c, ev| {
        if !ev.changed(&[0]) {
            return;
        }
        let Some(a) = nums(c, 0) else { return };
        if a.len() % 3 != 0 {
            return;
        }
        let out = a.chunks(3).flat_map(|t| [t[0], t[1]]).collect();
        c.setv(1, Value::None);
        c.set_arr(1, out);
    })
}

pub fn interpolate_numbers_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Index Position", 0.0), A("Array"), ON("result", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let pos = c.n(0);
        let i = pos.floor();
        let fr = pos - i;
        let Some(a) = nums(c, 1) else { return };
        if i < 0.0 {
            return;
        }
        let i = i as usize;
        if i + 1 >= a.len() {
            match a.last() {
                Some(v) => c.set(2, *v),
                None => c.setv(2, Value::None),
            }
            return;
        }
        let x = a[i] + (a[i + 1] - a[i]) * fr;
        c.set(2, x);
    })
}


/// arr[i] for a JavaScript index (fractional / negative / out of range: undefined)
fn js_at(a: &[f64], i: f64) -> Option<f64> {
    if i >= 0.0 && i.fract() == 0.0 && (i as usize) < a.len() { Some(a[i as usize]) } else { None }
}

/// Array.prototype.slice(start, end) indices
fn js_slice(a: &[f64], start: f64, end: Option<f64>) -> Vec<f64> {
    let len = a.len() as f64;
    let rel = |x: f64| -> usize {
        let x = if x.is_nan() { 0.0 } else { x.trunc() };
        (if x < 0.0 { (len + x).max(0.0) } else { x.min(len) }) as usize
    };
    let (s, e) = (rel(start), end.map_or(a.len(), rel));
    if s >= e { vec![] } else { a[s..e].to_vec() }
}

/// `len` values in groups of `n`, the last group padded with NaN (writes past the end)
fn groups(a: &[f64], n: usize) -> impl Iterator<Item = Vec<f64>> + '_ {
    a.chunks(n).map(move |c| { let mut v = c.to_vec(); v.resize(n, f64::NAN); v })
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

pub fn array_index_between(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Value", 0.0), ON("Index", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let Some(a) = nums(c, 0) else { return c.set(2, -1.0) };
        let n = c.n(1);
        if a.first().is_some_and(|f| n < *f) { return c.set(2, 0.0); }
        for i in 0..a.len().saturating_sub(1) {
            if n > a[i] && n < a[i + 1] { return c.set(2, (i + 1) as f64); }
        }
    })
}

pub fn array_merge_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array 0"), A("Array 1"), A("Array 2"), A("Array 3"), A("Array 4"), A("Array 5"), A("Array 6"), A("Array 7"), OA("Result"), ON("Array length", 0.0)];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3, 4, 5, 6, 7]) { return; }
        let out: Vec<f64> = (0..8).filter_map(|i| nums(c, i)).flat_map(|a| a.to_vec()).collect();
        let n = out.len();
        c.set_arr(8, out);
        c.set(9, n as f64);
    })
}

pub fn loop_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), OA("Array out")], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(1, Value::None) };
        let mut out: Vec<f64> = groups(&a, 3).flatten().collect();
        out.extend((0..3).map(|k| a.get(k).copied().unwrap_or(f64::NAN)));
        c.setv(1, Value::None);
        c.set_arr(1, out);
    })
}

pub fn reverse_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Reversed Array")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(1, vec![]),
        Ev::Change(0) => {
            let a = nums(c, 0).unwrap_or_default();
            let out = if a.len() >= 3 { a[..a.len() / 3 * 3].chunks(3).rev().flatten().copied().collect() } else { vec![] };
            c.set_arr(1, out);
        }
        _ => {}
    })
}

pub fn array4_to_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Result"), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else {
            c.set_arr(1, vec![]);
            return c.set(2, 0.0);
        };
        let out: Vec<f64> = groups(&a, 4).flat_map(|g| [g[0], g[1], g[2]]).collect();
        let n = out.len();
        c.setv(1, Value::None);
        c.set_arr(1, out);
        c.set(2, n as f64);
    })
}

pub fn rotate_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), F("Rotate amount", 0.0), OA("ArrayOut")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(2, vec![]),
        Ev::Change(0 | 1) => {
            let Some(a) = nums(c, 0) else { return };
            let n = -c.n(1) % a.len() as f64;
            let mut out = js_slice(&a, n, None);
            out.extend(js_slice(&a, 0.0, Some(n)));
            c.setv(2, Value::None);
            c.set_arr(2, out);
        }
        _ => {}
    })
}

pub fn array3_multiply(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array3x"), F("Mul X", 1.0), F("Mul Y", 1.0), F("Mul Z", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3]) { return; }
        match nums(c, 0) {
            Some(a) => {
                let m = [c.n(1), c.n(2), c.n(3)];
                c.set_arr(4, groups(&a, 3).flat_map(|g| [g[0] * m[0], g[1] * m[1], g[2] * m[2]]).collect());
            }
            None => c.setv(4, Value::None),
        }
    })
}

pub fn array_set_number_v3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Index", 0.0), F("Number", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(3, Value::None) };
        let (idx, v) = (c.n(1), c.n(2));
        c.set_arr(3, a.iter().enumerate().map(|(i, x)| if idx == i as f64 { v } else { *x }).collect());
    })
}

pub fn cut_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Source Array"), F("Remove from Start", 0.0), F("Remove From End", 0.0), OA("Cut Array"), ON("Array Length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        };
        let (start, end) = (c.n(1).max(0.0), c.n(2).max(0.0));
        let mut out = vec![];
        let mut i = start;
        while i < a.len() as f64 - end {
            out.push(js_at(&a, i).unwrap_or(f64::NAN));
            i += 1.0;
        }
        let n = out.len();
        c.setv(3, Value::None);
        c.set_arr(3, out);
        c.set(4, n as f64);
    })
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

pub fn array4_get_numbers(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Index", 0.0), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0), ON("W", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let Some(a) = nums(c, 0) else {
            for k in 0..4 { c.set(2 + k, 0.0); }
            return;
        };
        let ind = js_min(a.len() as f64 - 4.0, c.n(1) * 4.0);
        if a.len() as f64 > ind + 3.0 {
            for k in 0..4 {
                match js_at(&a, ind + k as f64) {
                    Some(v) => c.set(2 + k, v),
                    None => c.setv(2 + k, Value::None),
                }
            }
        }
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

pub fn copy_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), A("Array"), T("Reset"), A("Default"), OA("Result")], false, |c, ev| match ev {
        Ev::Trigger(2) | Ev::Change(3) => match nums(c, 3) {
            Some(a) => c.set_arr(4, a.to_vec()),
            None => c.setv(4, Value::None),
        },
        Ev::Trigger(0) => {
            if let Some(a) = nums(c, 1).filter(|a| !a.is_empty()) {
                c.set_arr(4, a.to_vec());
            }
        }
        _ => {}
    })
}

pub fn crop_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Source Array"), F("Start Index", 0.0), F("New Length", 20.0), OA("Cropped Array"), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        };
        let mut len = c.n(2).trunc(); // parseInt
        let start = c.n(1).abs().floor();
        let n = a.len() as f64;
        if start + len >= n { len = n - start; }
        if start + len <= n {
            let out = js_slice(&a, start, Some(start + len));
            let l = out.len();
            c.set_arr(3, out);
            c.set(4, l as f64);
        }
    })
}


/// arr[i] as JavaScript arithmetic sees it: undefined -> NaN
fn at_nan(a: &[f64], i: f64) -> f64 {
    js_at(a, i).unwrap_or(f64::NAN)
}

/// a JavaScript number output set to arr[i]: undefined is null
fn set_at(c: &mut Cx, port: usize, a: &[f64], i: f64) {
    match js_at(a, i) {
        Some(v) => c.set(port, v),
        None => c.setv(port, Value::None),
    }
}

pub fn array4(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Num Quadruplets", 100.0), F("X", 1.0), F("Y", 1.0), F("Z", 1.0), F("W", 1.0), OA("Array"), ON("Total Quadruplets", 0.0), ON("Array length", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev != Ev::Init && !ev.changed(&[0, 1, 2, 3, 4]) { return; }
        let num = c.limit("Array4", (c.n(0) * 4.0).floor().max(0.0), MAX_ELEMENTS);
        let q = [c.n(1), c.n(2), c.n(3), c.n(4)];
        // the loop writes whole quadruplets: a count that is not a multiple of 4 grows to one
        let out: Vec<f64> = (0..(num as usize).div_ceil(4)).flat_map(|_| q).collect();
        c.set_arr(5, out);
        c.set(6, num / 4.0);
        c.set(7, num);
    })
}

/// Ops.Array.ArrayContains (old): a string SearchValue, so only string arrays can contain it
pub fn array_contains(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), S("SearchValue", ""), ON("Found", 0.0), ON("Index", -1.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let v = c.v(0);
        let idx = match &v {
            Value::Arr(_) => -1.0,
            Value::Obj(o) => match o.downcast_ref::<StrArray>() {
                Some(a) => { let s = c.s(1); a.0.iter().position(|x| x.as_str() == s).map_or(-1.0, |i| i as f64) }
                None => return,
            },
            _ => return,
        };
        c.set(3, idx);
        c.set_bool(2, idx > -1.0);
    })
}

/// Ops.Array.ArraySetNumber: the copy is taken once (or on Reset); after the first Execute the input
/// no longer resets it
pub fn array_set_number(b: &mut Builder) -> Box<dyn Op> {
    let mut arr: Vec<f64> = vec![];
    let mut has_out = false;
    let mut listen = true;
    func(b, &[T("Execute"), A("Array"), F("Index", 0.0), F("Number", 1.0), T("Reset"), OT("Next"), OA("Result")], false, move |c, ev| {
        let copy = |c: &mut Cx, arr: &mut Vec<f64>, has_out: &mut bool, force: bool| {
            let Some(a) = nums(c, 1) else { return };
            if force || !*has_out {
                *arr = a.to_vec();
                c.setv(6, Value::None);
                c.set_arr(6, arr.clone());
                *has_out = true;
            }
        };
        match ev {
            Ev::Trigger(4) => copy(c, &mut arr, &mut has_out, true),
            Ev::Change(1) if listen => copy(c, &mut arr, &mut has_out, false),
            Ev::Trigger(0) => {
                let Some(a) = nums(c, 1) else { return };
                arr.resize(a.len(), f64::NAN);
                let idx = c.n(2).floor();
                if idx >= 0.0 { js_store(&mut arr, idx, c.n(3)); }
                listen = false;
                c.setv(6, Value::None);
                c.set_arr(6, arr.clone());
                has_out = true;
                c.trig(5);
            }
            _ => {}
        }
    })
}

pub fn gate_array_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), B("Pass Through", true), S("When False", "keep last array"), OA("Array Out")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        if c.b(1) {
            match nums(c, 0) {
                Some(a) => c.set_arr(3, a.to_vec()),
                None => c.setv(3, Value::None),
            }
        } else if c.s(2) == "null" {
            c.setv(3, Value::None);
        }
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

pub fn array_pack3_simple(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array 1"), A("Array 2"), A("Array 3"), OA("Array out"), ON("Num Points", 0.0), ON("Array length", 0.0)];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let arrs = [nums(c, 0), nums(c, 1), nums(c, 2)];
        if arrs.iter().all(|a| a.is_none()) {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        }
        let len = arrs.iter().flatten().next().map_or(0, |a| a.len());
        let zeros = Rc::new(vec![0.0; len]);
        let [a1, a2, a3] = arrs.map(|a| a.unwrap_or_else(|| zeros.clone()));
        if a1.len() != a2.len() || a2.len() != a3.len() { return; }
        let out: Vec<f64> = (0..a1.len()).flat_map(|i| [a1[i], a2[i], a3[i]]).collect();
        let n = out.len();
        c.set_arr(3, out);
        c.set(4, n as f64 / 3.0);
        c.set(5, n as f64);
    })
}

pub fn array2_to_3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array2x"), OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(1, Value::None) };
        if a.len() % 2 != 0 {
            c.setv(1, Value::None);
            c.set(2, 0.0);
            return c.set(3, 0.0);
        }
        let out: Vec<f64> = a.chunks(2).flat_map(|p| [p[0], p[1], 0.0]).collect();
        let n = out.len();
        c.set_arr(1, out);
        c.set(2, n as f64 / 3.0);
        c.set(3, n as f64);
    })
}

pub fn array4_set_number(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array"), F("Index", 0.0), F("Value X", 1.0), F("Value Y", 1.0), F("Value Z", 1.0), F("Value W", 1.0), OA("Result")];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3, 4, 5]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(6, Value::None) };
        let idx = c.n(1);
        let v = [c.n(2), c.n(3), c.n(4), c.n(5)];
        let out = groups(&a, 4).enumerate().flat_map(|(q, g)| if idx == q as f64 { v } else { [g[0], g[1], g[2], g[3]] }).collect();
        c.set_arr(6, out);
    })
}

pub fn interpolate_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Index Position", 0.0), A("Array"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let pos = c.n(0);
        let Some(a) = nums(c, 1) else { return };
        if pos < 0.0 { return; }
        let len = a.len() as f64;
        let max_idx = (len / 3.0 - 1.0).floor();
        if pos.floor() == max_idx {
            for k in 0..3 { set_at(c, 2 + k, &a, len - 3.0 + k as f64); }
            return;
        }
        let fr = pos - pos.floor();
        let i = (pos.floor() * 3.0) % len;
        for k in 0..3 {
            let (v, v2) = (at_nan(&a, i + k as f64), at_nan(&a, i + 3.0 + k as f64));
            c.set(2 + k, v + (v2 - v) * fr);
        }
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

pub fn random_numbers_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Seed", 1.0), F("Min", 0.0), F("Max", 1.0), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0), ON("W", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev != Ev::Init && !ev.changed(&[0, 1, 2]) { return; }
        let (lo, hi) = (c.n(1), c.n(2));
        let seed = c.n(0);
        c.e.random_seed = (if seed.is_nan() { 0.0 } else { seed }).abs() * 571.1 + 1.0;
        for k in 0..4 {
            let r = c.e.seeded_random() * (hi - lo) + lo;
            c.set(3 + k, r);
        }
    })
}

/// names for the registry
pub fn register(r: &mut std::collections::HashMap<&'static str, fn(&mut Builder) -> Box<dyn Op>>) {
    let list: &[(&'static str, fn(&mut Builder) -> Box<dyn Op>)] = &[
        ("Ops.Array.EmptyArray", empty_array),
        ("Ops.Array.ArrayTrigger", array_trigger),
        ("Ops.Array.CopyArraySimple", copy_array_simple),
        ("Ops.Array.ArrayAbs", array_abs),
        ("Ops.Array.Math.ArraySqrt", array_sqrt),
        ("Ops.Array.Math.ArrayFloor", array_floor),
        ("Ops.Array.Math.ArrayCeil", array_ceil),
        ("Ops.Array.Math.ArrayFract", array_fract),
        ("Ops.Array.Math.ArrayMax", array_max),
        ("Ops.Array.Math.ArrayMin", array_min),
        ("Ops.Array.Math.ArrayClamp", array_clamp),
        ("Ops.Array.ArrayReverse", array_reverse),
        ("Ops.Array.FlattenArray", flatten_array),
        ("Ops.Array.ArrayContains_v2", array_contains_v2),
        ("Ops.Array.ArrayRemoveFalsy", array_remove_falsy),
        ("Ops.Array.FilterValidArray", filter_valid_array),
        ("Ops.Array.ArrayIteratorNumbers", array_iterator_numbers),
        ("Ops.Array.ArraySumPrevious", array_sum_previous),
        ("Ops.Array.Math.ArraySumUp", array_sum_up),
        ("Ops.Array.SetNumberArray", set_number_array),
        ("Ops.Array.SetNumbersArray3", set_numbers_array3),
        ("Ops.Array.Array3To2", array3_to_2),
        ("Ops.Array.InterpolateNumbersArray", interpolate_numbers_array),
        ("Ops.Array.Math.ArrayModulo", array_modulo),
        ("Ops.Array.Math.ArrayPow", array_pow),
        ("Ops.Array.ArrayIndexBetween", array_index_between),
        ("Ops.Array.ArrayMerge_v3", array_merge_v3),
        ("Ops.Array.PointArray.LoopArray3", loop_array3),
        ("Ops.Array.ReverseArray3", reverse_array3),
        ("Ops.Array.Array4toArray3", array4_to_array3),
        ("Ops.Array.RotateArray", rotate_array),
        ("Ops.Array.Array3Multiply", array3_multiply),
        ("Ops.Array.ArraySetNumber_v3", array_set_number_v3),
        ("Ops.Array.CutArray", cut_array),
        ("Ops.Array.ArraySmoothStep", array_smooth_step),
        ("Ops.Array.Array4GetNumbers", array4_get_numbers),
        ("Ops.Array.ArrayDivide", array_divide),
        ("Ops.Array.CopyArray", copy_array),
        ("Ops.Array.CropArray", crop_array),
        ("Ops.Array.Array4", array4),
        ("Ops.Array.ArrayContains", array_contains),
        ("Ops.Array.ArraySetNumber", array_set_number),
        ("Ops.Array.GateArray_v2", gate_array_v2),
        ("Ops.Array.Math.ArraySin", array_sin),
        ("Ops.Array.ArrayPack3Simple", array_pack3_simple),
        ("Ops.Array.Array2To3", array2_to_3),
        ("Ops.Array.Array4SetNumber", array4_set_number),
        ("Ops.Array.InterpolateNumbersArray3", interpolate_numbers_array3),
        ("Ops.Array.Math.Array3Sum", array3_sum),
        ("Ops.Math.RandomNumbers_v3", random_numbers_v3),
    ];
    for (n, f) in list {
        r.insert(n, *f);
    }
}
