//! Ops.Array.StringToArray_v2 / _v3; its `StringToArray` also runs Ops.Array.ParseArray_v2 (legacy)

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::array::util::{StrArray, set_array_twice};
use crate::ops::js::{js_number, js_number_to_string, js_split, js_trim, parse_float};

pub(super) struct StringToArray {
    pub(super) text: PortId,
    pub(super) separator: PortId,
    pub(super) numbers: PortId,
    /// StringToArray_v2 only
    pub(super) trim: Option<PortId>,
    pub(super) split_lines: Option<PortId>,
    pub(super) arr: PortId,
    pub(super) parsed: PortId,
    pub(super) len: PortId,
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
    pub(super) fn parse(&mut self, e: &mut Engine) {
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

// Ops.Array.StringToArray_v3
// "Auto" makes numeric items numbers and keeps the rest strings. A mixed array has no native form: it becomes
// a string array (the numbers printed as JavaScript does), all-numeric results a number array.
fn is_numeric(s: &str) -> bool {
    // CABLES.isNumeric: !isNaN(parseFloat(n)) && isFinite(n)
    !parse_float(s).is_nan() && js_number(s).is_finite()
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
