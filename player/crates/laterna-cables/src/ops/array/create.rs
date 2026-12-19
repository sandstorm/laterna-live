//! Ops.Array.*: arrays made from values, strings and other ports, and arrays turned into strings.

use crate::engine::{Builder, Dir, Engine, Kind, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::{js_loop_count, set_array_twice, StrArray};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_number, js_number_to_string, js_split, js_trim};
use crate::ops::multiport::{Multi, multi_op};
use std::rc::Rc;

// Ops.Array.Array_v3 -----------------------------------------------------------------------------

struct ArrayV3 {
    length: PortId,
    mode: PortId,
    default_value: PortId,
    reverse: PortId,
    out: PortId,
    out_length: PortId,
    /// selectIndex: only replaced when the switch holds a known value
    select: u8,
}

const MODE_NUMBER: u8 = 0;

const MODE_1_TO_4: u8 = 1;

const MODE_0_TO_1: u8 = 2;

pub fn array_v3(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayV3 {
        length: b.in_float("Array length", 10.0),
        mode: b.in_string("Mode select", "Number"),
        default_value: b.in_float("Default Value", 0.0),
        reverse: b.in_bool("Reverse", false),
        out: b.out_array("Array"),
        out_length: b.out_number("Array length out"),
        select: MODE_NUMBER,
    };
    op.on_filter_change(b.e);
    Box::new(op)
}

impl ArrayV3 {
    fn on_filter_change(&mut self, e: &mut Engine) {
        match e.get(self.mode).as_str().as_str() {
            "Number" => self.select = MODE_NUMBER,
            "1,2,3,4" => self.select = MODE_1_TO_4,
            "0-1" => self.select = MODE_0_TO_1,
            _ => {}
        }
        self.reset(e);
    }

    fn reset(&mut self, e: &mut Engine) {
        let len = e.limit("Array", e.num(self.length), MAX_ELEMENTS);
        let value = e.num(self.default_value);
        let mut arr = Vec::new();
        // `for (i = 0; i < arrLength; i++)` with a possibly fractional / NaN length
        let count = || (0..).map(|i| i as f64).take_while(|&i| i < len);
        match self.select {
            MODE_NUMBER => arr.extend(count().map(|_| value)),
            MODE_1_TO_4 => arr.extend(count()),
            _ => {
                if len > 1.0 {
                    arr.extend(count().map(|i| i / (len - 1.0)));
                } else {
                    arr.push(0.0);
                }
            }
        }
        if e.bool(self.reverse) {
            arr.reverse();
        }
        let n = arr.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(arr)));
        e.set_num(self.out_length, n);
    }
}

impl Op for ArrayV3 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode {
            self.on_filter_change(e);
        } else if p == self.reverse || p == self.default_value || p == self.length {
            self.reset(e);
        }
    }
}

// Ops.Array.ParseArray_v2 (legacy) and Ops.Array.StringToArray_v2 ----------------------------------

struct StringToArray {
    text: PortId,
    separator: PortId,
    numbers: PortId,
    /// StringToArray_v2 only
    trim: Option<PortId>,
    split_lines: Option<PortId>,
    arr: PortId,
    parsed: PortId,
    len: PortId,
}

pub fn parse_array_v2(b: &mut Builder) -> Box<dyn Op> {
    let text = b.in_string("text", "1,2,3");
    let separator = b.in_string("separator", ",");
    let numbers = b.in_bool("Numbers", true);
    let parsed = b.out_trigger("Parsed");
    let arr = b.out_array("array");
    let len = b.out_number("length");
    let mut op = StringToArray { text, separator, numbers, trim: None, split_lines: None, arr, parsed, len };
    op.parse(b.e);
    Box::new(op)
}

pub fn string_to_array_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut op = StringToArray {
        text: b.in_string("text", "1,2,3"),
        separator: b.in_string("separator", ","),
        numbers: b.in_bool("Numbers", true),
        trim: Some(b.in_bool("Trim", true)),
        split_lines: Some(b.in_bool("Split Lines", false)),
        arr: b.out_array("array"),
        parsed: b.out_trigger("Parsed"),
        len: b.out_number("length"),
    };
    op.parse(b.e);
    Box::new(op)
}

impl StringToArray {
    fn parse(&mut self, e: &mut Engine) {
        if !e.bool(self.text) {
            set_array_twice(e, self.arr, Value::Arr(Rc::new(vec![])));
            e.set_num(self.len, 0.0);
            return;
        }
        let v2 = self.trim.is_some();
        let trim = self.trim.is_some_and(|p| e.bool(p));
        let mut text = e.get(self.text).as_str();
        if trim {
            text = js_trim(&text).to_string();
        }
        let mut sep = e.get(self.separator).as_str();
        if v2 && sep == "\\n" {
            sep = "\n".into();
        }
        if self.split_lines.is_some_and(|p| e.bool(p)) {
            sep = "\n".into();
        }
        let mut r = js_split(&text, &sep);
        if r.last().is_some_and(|s| s.is_empty()) {
            r.pop();
        }
        e.set_num(self.len, r.len() as f64);
        if trim {
            for s in &mut r {
                *s = js_trim(s).to_string();
            }
        }
        let v = if e.bool(self.numbers) {
            Value::Arr(Rc::new(r.iter().map(|s| js_number(s)).collect()))
        } else {
            Value::Obj(Rc::new(StrArray(r)))
        };
        if v2 {
            e.set(self.arr, v); // setRef
        } else {
            set_array_twice(e, self.arr, v);
        }
        e.trigger(self.parsed);
    }
}

impl Op for StringToArray {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.parse(e); // every in port parses
    }
}

// Ops.Array.ArrayToString_v3 ------------------------------------------------------------------------

struct ArrayToStringV3 {
    arr: PortId,
    separator: PortId,
    prefix: PortId,
    new_line: PortId,
    out: PortId,
}

pub fn array_to_string_v3(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayToStringV3 {
        arr: b.in_array("Array"),
        separator: b.in_string("Seperator", ","),
        prefix: b.in_string("Prefix", ""),
        new_line: b.in_bool("New Line", false),
        out: b.out_string("Result"),
    })
}

impl Op for ArrayToStringV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let prefix = e.get(self.prefix).as_str();
        let mut sep = e.get(self.separator).as_str();
        if e.bool(self.new_line) {
            sep.push('\n');
        }
        sep += &prefix;
        // Array.prototype.join; undefined/null elements (NaN here) would print "" in JavaScript
        let items: Option<Vec<String>> = match e.get(self.arr) {
            Value::Arr(a) => Some(a.iter().map(|&x| js_number_to_string(x)).collect()),
            Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| s.0.clone()),
            _ => None,
        };
        let result = items.map_or(String::new(), |items| prefix + &items.join(&sep));
        e.set(self.out, Value::Str(result.into()));
    }
}

// Ops.Array.Array_v2 ----------------------------------------------------------------------------------

struct ArrayV2 {
    length: PortId,
    mode: PortId,
    default_value: PortId,
    out: PortId,
    out_length: PortId,
    /// selectIndex: 0 Number, 1 "1,2,3,4", 2 "0-1", 3 "1-0"; kept for unknown values
    select: u8,
}

pub fn array_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayV2 {
        length: b.in_float("Array length", 10.0),
        mode: b.in_string("Mode select", "Number"),
        default_value: b.in_float("Default Value", 0.0),
        out: b.out_array("Array"),
        out_length: b.out_number("Array length out"),
        select: 0,
    };
    op.on_filter_change(b.e);
    op.reset(b.e);
    Box::new(op)
}

impl ArrayV2 {
    fn on_filter_change(&mut self, e: &mut Engine) {
        let mode = e.get(self.mode).as_str();
        if let Some(i) = ["Number", "1,2,3,4", "0-1", "1-0"].iter().position(|m| *m == mode) {
            self.select = i as u8;
        }
        self.reset(e);
    }

    fn reset(&mut self, e: &mut Engine) {
        let len = e.limit("Array", e.num(self.length), MAX_ELEMENTS);
        let value = e.num(self.default_value);
        let idx = (0..js_loop_count(len)).map(|i| i as f64);
        let arr: Vec<f64> = match self.select {
            0 => idx.map(|_| value).collect(),
            1 => idx.collect(),
            2 => idx.map(|i| i / len).collect(),
            _ => idx.map(|i| 1.0 - i / len).collect(),
        };
        let n = arr.len() as f64;
        e.set(self.out, Value::Arr(Rc::new(arr))); // setRef
        e.set_num(self.out_length, n);
    }
}

impl Op for ArrayV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode {
            self.on_filter_change(e);
        } else if p == self.default_value || p == self.length {
            self.reset(e);
        }
    }
}

// Ops.Array.ArrayBuffer ------------------------------------------------------------------------

struct ArrayBuffer {
    exec: PortId,
    val: PortId,
    next: PortId,
    out: PortId,
    out_length: PortId,
    max_length: PortId,
    reset: PortId,
    arr: Vec<f64>,
}

pub fn array_buffer(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayBuffer {
        exec: b.in_trigger("exec"),
        val: b.in_float("Value", 0.0),
        next: b.out_trigger("Trigger out"),
        out: b.out_array("Result"),
        out_length: b.out_number("Array length"),
        max_length: b.in_float("Max Length", 100.0),
        reset: b.in_trigger("Reset"),
        arr: Vec::new(),
    };
    op.do_reset(b.e);
    Box::new(op)
}

impl ArrayBuffer {
    fn do_reset(&mut self, e: &mut Engine) {
        let n = e.num(self.max_length).floor().abs();
        let n = if n.is_finite() { e.limit("ArrayBuffer", n, MAX_ELEMENTS) as usize } else { 0 };
        self.arr = vec![0.0; n];
        set_array_twice(e, self.out, Value::Arr(Rc::new(self.arr.clone())));
        e.set_num(self.out_length, 0.0);
    }
}

impl Op for ArrayBuffer {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.max_length {
            self.do_reset(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.do_reset(e);
        } else if p == self.exec {
            let v = e.num(self.val);
            // with length 0, arr[-1] = v adds no element
            if let Some(last) = self.arr.len().checked_sub(1) {
                self.arr.rotate_left(1);
                self.arr[last] = v;
            }
            e.set(self.out, Value::Arr(Rc::new(self.arr.clone())));
            e.set_num(self.out_length, self.arr.len() as f64);
            e.trigger(self.next);
        }
    }
}

// Ops.Array.StringToArray_v3 ----------------------------------------------------------------------------
// "Auto" makes numeric items numbers and keeps the rest strings. A mixed array has no native form: it becomes
// a string array (the numbers printed as JavaScript does), all-numeric results a number array.

fn is_numeric(s: &str) -> bool {
    // CABLES.isNumeric: !isNaN(parseFloat(n)) && isFinite(n)
    !crate::ops::js::parse_float(s).is_nan() && js_number(s).is_finite()
}

pub fn string_to_array_v3(b: &mut Builder) -> Box<dyn Op> {
    use crate::ops::func::{func, Ev, P::*};
    let ports = [
        S("text", "1,2,3"), S("Separator", ","), S("Custom Separator", ""), S("Line Breaks", "Separator"), S("Type", "Auto"),
        B("Trim", true), B("Replace Nan", true), F("Replace Nan Value", -1.0), OA("array"), OT("Parsed"), ON("length", 0.0),
    ];
    func(b, &ports, true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(_)) {
            return;
        }
        let text = c.s(0);
        if text.is_empty() {
            c.setv(8, Value::Arr(Rc::new(vec![])));
            c.set(10, 0.0);
            return;
        }
        let trim = c.b(5);
        let text = if trim { js_trim(&text).to_string() } else { text.to_string() };
        let sep = match c.s(1).as_str() {
            "Line Break" => "\n".to_string(),
            "Tab" => "\t".to_string(),
            "Custom" => c.s(2).to_string(),
            s => s.to_string(),
        };
        let mut r = js_split(&text, &sep);
        if c.s(3) == "Separator" {
            r = js_split(&r.join("\n"), "\n");
        }
        if r.last().is_some_and(|s| s.is_empty()) {
            r.pop();
        }
        c.set(10, r.len() as f64);
        if trim {
            for s in &mut r {
                *s = js_trim(s).to_string();
            }
        }
        let v = match c.s(4).as_str() {
            "Numbers" => {
                let (repl, nan) = (c.b(6), c.n(7));
                Value::Arr(Rc::new(
                    r.iter()
                        .map(|s| {
                            let n = js_number(s);
                            // isNumeric(Number) is false for NaN and infinities
                            if repl && !n.is_finite() { nan } else { n }
                        })
                        .collect(),
                ))
            }
            "Strings" => Value::Obj(Rc::new(StrArray(r))),
            _ => {
                if r.iter().all(|s| is_numeric(s)) {
                    Value::Arr(Rc::new(r.iter().map(|s| js_number(s)).collect()))
                } else {
                    Value::Obj(Rc::new(StrArray(r.iter().map(|s| if is_numeric(s) { js_number_to_string(js_number(s)) } else { s.clone() }).collect())))
                }
            }
        };
        c.setv(8, v);
        c.trig(9);
    })
}

/// Ops.Array.ArrayPack: interleaves up to 8 arrays of equal length
pub fn array_pack(b: &mut Builder) -> Box<dyn Op> {
    let names = ["Array 0", "Array 1", "Array 2", "Array 3", "Array 4", "Array 5", "Array 6", "Array 7"];
    let out = b.out_array("Result");
    let ins: Vec<PortId> = names.iter().map(|n| b.in_array(n)).collect();
    Box::new(ArrayPack { ins, out })
}

struct ArrayPack {
    ins: Vec<PortId>,
    out: PortId,
}

impl Op for ArrayPack {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if !self.ins.contains(&p) {
            return;
        }
        let arrays: Vec<Rc<Vec<f64>>> = self.ins.iter().filter_map(|p| if let Value::Arr(a) = e.get(*p) { Some(a.clone()) } else { None }).collect();
        if arrays.is_empty() || arrays.iter().any(|a| a.len() != arrays[0].len()) {
            e.set(self.out, Value::None);
            return;
        }
        let mut r = Vec::with_capacity(arrays.len() * arrays[0].len());
        for j in 0..arrays[0].len() {
            for a in &arrays {
                r.push(a[j]);
            }
        }
        e.set(self.out, Value::Arr(Rc::new(r)));
    }
}

/// Ops.Array.NumbersToArrayMultiPort_v2
pub fn numbers_to_array_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Numbers", Dir::In, Kind::Value, 2);
    let out = b.out_array("Result");
    let num = b.out_number("Num Values");
    multi_op(m, vec![], vec![out, num], |o, e| {
        // parseFloat(v) || 0
        let arr: Vec<f64> = o
            .multi
            .ports()
            .iter()
            .map(|p| {
                let v = match e.get(*p) {
                    Value::Str(s) => crate::ops::js::parse_float(s),
                    v => v.num(),
                };
                if v.is_nan() { 0.0 } else { v }
            })
            .collect();
        let n = arr.len();
        e.set(o.outs[0], Value::Arr(Rc::new(arr)));
        e.set_num(o.outs[1], n as f64);
    })
}

pub fn empty_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[OA("Result")], true, |c, ev| {
        if ev == Ev::Init {
            c.set_arr(0, vec![]);
        }
    })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Array.Array_v2", array_v2);
    r.insert("Ops.Array.Array_v3", array_v3);
    r.insert("Ops.Array.ArrayBuffer", array_buffer);
    r.insert("Ops.Array.ArrayPack", array_pack);
    r.insert("Ops.Array.ArrayToString_v3", array_to_string_v3);
    r.insert("Ops.Array.EmptyArray", empty_array);
    r.insert("Ops.Array.NumbersToArrayMultiPort_v2", numbers_to_array_multi_port_v2);
    r.insert("Ops.Array.ParseArray_v2", parse_array_v2);
    r.insert("Ops.Array.StringToArray_v2", string_to_array_v2);
    r.insert("Ops.Array.StringToArray_v3", string_to_array_v3);
}
