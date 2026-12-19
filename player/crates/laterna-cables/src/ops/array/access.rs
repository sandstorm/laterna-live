//! Ops.Array.*: reading, writing and searching elements, length, iteration.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::{nums, StrArray};
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use crate::ops::js::{js_store, js_trim};

pub fn array_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), A("Array"), OT("Trigger out"), OA("Result")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = c.v(1);
            c.setv(3, v);
            c.trig(2);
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

pub fn array_set_number_v3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Index", 0.0), F("Number", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(3, Value::None) };
        let (idx, v) = (c.n(1), c.n(2));
        c.set_arr(3, a.iter().enumerate().map(|(i, x)| if idx == i as f64 { v } else { *x }).collect());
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

/// `arr[i]` of a JS array port value (numbers or strings); None = undefined.
fn arr3_index(v: &Value, i: f64) -> Option<Value> {
    if !(i >= 0.0) || i.fract() != 0.0 {
        return None;
    }
    let i = i as usize;
    match v {
        Value::Arr(a) => a.get(i).map(|x| Value::Num(*x)),
        Value::Obj(o) => o.downcast_ref::<StrArray>().and_then(|s| s.0.get(i)).map(|s| Value::Str(s.as_str().into())),
        _ => None,
    }
}

/// JS parseFloat: the longest numeric prefix after leading whitespace.
fn arr3_parse_float(s: &str) -> f64 {
    let t = js_trim(s);
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    let neg = t.starts_with('-');
    if body.starts_with("Infinity") {
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    for end in (1..=t.len()).rev() {
        if !t.is_char_boundary(end) {
            continue;
        }
        let p = &t[..end];
        if !p.ends_with(|c: char| c.is_ascii_digit() || c == '.') {
            continue;
        }
        if let Ok(x) = p.parse::<f64>() {
            return x;
        }
    }
    f64::NAN
}

// Ops.Array.ArrayGetNumber ---------------------------------------------------------------------

struct ArrayGetNumber {
    array: PortId,
    index: PortId,
    invalid: PortId,
    value: PortId,
    valid: PortId,
}

pub fn array_get_number(b: &mut Builder) -> Box<dyn Op> {
    let op = ArrayGetNumber {
        array: b.in_array("array"),
        index: b.in_float("index", 0.0),
        invalid: b.in_float("Value Invalid Index", 0.0),
        value: b.out_number("value"),
        valid: b.out_number("Valid Index"),
    };
    // outBoolNum("Valid Index", true): booleans as 0/1
    b.e.set_num(op.valid, 1.0);
    Box::new(op)
}

impl Op for ArrayGetNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.array && p != self.index {
            return;
        }
        let arr = e.get(self.array).clone();
        if matches!(arr, Value::None) {
            return;
        }
        // isNaN(input) ? invalid : parseFloat(input)
        let num = match arr3_index(&arr, e.num(self.index)) {
            None => f64::NAN,
            Some(Value::Num(x)) => x,
            Some(v) => {
                if v.num().is_nan() { f64::NAN } else { arr3_parse_float(&v.as_str()) }
            }
        };
        if num.is_nan() {
            let inv = e.num(self.invalid);
            e.set_num(self.value, inv);
            e.set_num(self.valid, 0.0);
        } else {
            e.set_num(self.valid, 1.0);
            e.set_num(self.value, num);
        }
    }
}

// Ops.Array.ArrayGetString ---------------------------------------------------------------------

struct ArrayGetString {
    array: PortId,
    index: PortId,
    result: PortId,
}

pub fn array_get_string(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayGetString { array: b.in_array("array"), index: b.in_float("index", 0.0), result: b.out_string("result") })
}

impl Op for ArrayGetString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let arr = e.get(self.array).clone();
        if matches!(arr, Value::None) {
            return;
        }
        // result.set(arr[index]): the raw element (a number stays a number), undefined -> None
        let v = arr3_index(&arr, e.num(self.index)).unwrap_or(Value::None);
        e.set(self.result, v);
    }
}

// Ops.Array.ArrayLength_v2 -----------------------------------------------------------------------

struct ArrayLengthV2 {
    arr: PortId,
    len: PortId,
}

pub fn array_length_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayLengthV2 { arr: b.in_array("array"), len: b.out_number("length") })
}

impl Op for ArrayLengthV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let l = match e.get(self.arr) {
            Value::Arr(a) => a.len(),
            Value::Obj(o) => o.downcast_ref::<StrArray>().map_or(0, |s| s.0.len()),
            _ => 0,
        };
        e.set(self.len, Value::Num(l as f64));
    }
}

/// Ops.Array.ArrayLength (-1 without an array)
pub fn array_length(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("array"), ON("length", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let l = match c.v(0) {
                Value::Arr(a) => a.len() as f64,
                Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| s.0.len() as f64).unwrap_or(-1.0),
                _ => -1.0,
            };
            c.set(1, l);
        }
    })
}

/// Ops.Array.ArrayChangedTrigger (legacy)
pub fn array_changed_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OT("Changed Trigger"), OA("New Array")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(2, v);
            c.trig(1);
        }
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.ArrayChangedTrigger", array_changed_trigger);
    r.insert("Ops.Array.ArrayContains_v2", array_contains_v2);
    r.insert("Ops.Array.ArrayContains", array_contains);
    r.insert("Ops.Array.ArrayGetNumber", array_get_number);
    r.insert("Ops.Array.ArrayGetString", array_get_string);
    r.insert("Ops.Array.ArrayIndexBetween", array_index_between);
    r.insert("Ops.Array.ArrayIteratorNumbers", array_iterator_numbers);
    r.insert("Ops.Array.ArrayLength_v2", array_length_v2);
    r.insert("Ops.Array.ArrayLength", array_length);
    r.insert("Ops.Array.ArraySetNumber_v3", array_set_number_v3);
    r.insert("Ops.Array.ArraySetNumber", array_set_number);
    r.insert("Ops.Array.ArrayTrigger", array_trigger);
    r.insert("Ops.Array.SetNumberArray", set_number_array);
}
