//! Ops.String.*: strings.

use crate::engine::{Builder, Dir, Engine, Kind, MAX_TEXT, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::array::util::StrArray;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::js_number_to_string;
use crate::ops::multiport::{Multi, multi_op, switch_op, switch_update, truthy};
use crate::ops::vars::out_string;
use std::rc::Rc;

/// JavaScript String(v) for the values string ports carry.
fn js_string(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        Value::Num(n) => js_number_to_string(*n),
        Value::Bool(b) => b.to_string(),
        Value::None => "null".into(),
        _ => String::new(),
    }
}

fn set_str(e: &mut Engine, p: PortId, s: String) {
    e.set(p, Value::Str(s.into()));
}

// --- NumberToString_v2 ---

struct NumberToStringV2 {
    val: PortId,
    dec: PortId,
    out: PortId,
}

pub fn number_to_string_v2(b: &mut Builder) -> Box<dyn Op> {
    let val = b.in_float("Number", 0.0);
    let dec = b.in_float("Decimal Places", 4.0);
    let out = b.out_string("Result");
    let op = NumberToStringV2 { val, dec, out };
    op.update(b.e); // updateDecm(); update();
    Box::new(op)
}

impl NumberToStringV2 {
    fn update(&self, e: &mut Engine) {
        let dp = e.num(self.dec);
        let do_dec = dp < 100.0;
        let v = e.num(self.val);
        let s = if do_dec {
            let decm = 10f64.powf(dp);
            js_number_to_string((v * decm + 0.5).floor() / decm) // Math.round
        } else if e.get(self.val).truthy() {
            js_string(e.get(self.val))
        } else {
            "0".into()
        };
        set_str(e, self.out, s);
    }
}

impl Op for NumberToStringV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}

// --- StringEditor ---

struct StringEditor {
    v: PortId,
    out: PortId,
}

pub fn string_editor(b: &mut Builder) -> Box<dyn Op> {
    let v = b.in_string("value", "");
    b.in_string("Syntax", "text");
    let out = b.out_string("Result");
    Box::new(StringEditor { v, out })
}

impl Op for StringEditor {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.v {
            let v = e.get(self.v).clone();
            e.set(self.out, v);
        }
    }
}

// --- Concat_v2 ---

struct ConcatV2 {
    s1: PortId,
    s2: PortId,
    nl: PortId,
    active: PortId,
    out: PortId,
}

pub fn concat_v2(b: &mut Builder) -> Box<dyn Op> {
    let s1 = b.in_string("string1", "ABC");
    let s2 = b.in_string("string2", "XYZ");
    let nl = b.in_bool("New Line", false);
    let active = b.in_bool("Active", true);
    let out = b.out_string("result");
    let op = ConcatV2 { s1, s2, nl, active, out };
    op.exec(b.e);
    Box::new(op)
}

impl ConcatV2 {
    fn exec(&self, e: &mut Engine) {
        if !e.get(self.active).truthy() {
            let v = e.get(self.s1).clone();
            e.set(self.out, v);
            return;
        }
        let (a, b) = (e.get(self.s1).truthy(), e.get(self.s2).truthy());
        let s1 = if a { js_string(e.get(self.s1)) } else { String::new() };
        let s2 = if b { js_string(e.get(self.s2)) } else { String::new() };
        let nl = if a && b && e.get(self.nl).truthy() { "\n" } else { "" };
        set_str(e, self.out, s1 + nl + &s2);
    }
}

impl Op for ConcatV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.exec(e);
    }
}

// --- ConcatMulti_v2 ---

struct ConcatMultiV2 {
    strs: Vec<PortId>,
    spaces: PortId,
    newlines: PortId,
    out: PortId,
}

pub fn concat_multi_v2(b: &mut Builder) -> Box<dyn Op> {
    let strs = (0..8).map(|i| b.in_string(&format!("string {}", i), "")).collect();
    let spaces = b.in_bool("add spaces", false);
    let newlines = b.in_bool("new lines", false);
    b.hide(spaces);
    b.hide(newlines);
    let out = b.out_string("concat string");
    Box::new(ConcatMultiV2 { strs, spaces, newlines, out })
}

impl Op for ConcatMultiV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let space = e.get(self.spaces).truthy();
        let newlines = e.get(self.newlines).truthy();
        let mut s = String::new();
        let mut nl = "";
        for (i, &p) in self.strs.iter().enumerate() {
            let v = e.get(p);
            if !v.truthy() {
                continue;
            }
            if i > 0 && space {
                s.push(' ');
            }
            if i > 0 && newlines {
                nl = "\n"; // stays set for the following strings
            }
            s.push_str(nl);
            s.push_str(&js_string(v));
        }
        set_str(e, self.out, s);
    }
}

// --- StringCompose_v3 ---

struct StringComposeV3 {
    format: PortId,
    args: Vec<PortId>,
    out: PortId,
}

pub fn string_compose_v3(b: &mut Builder) -> Box<dyn Op> {
    let format = b.in_string("Format", "hello $a, $b $c und $d");
    let mut args = vec![b.in_string("String A", "world")];
    for (n, d) in [("B", 1.0), ("C", 2.0), ("D", 3.0)] {
        let p = b.in_string(&format!("String {}", n), "");
        b.e.ports[p].value = Value::Num(d); // op.inString('String B', 1)
        args.push(p);
    }
    args.push(b.in_string("String E", ""));
    args.push(b.in_string("String F", ""));
    let out = b.out_string("Result");
    let op = StringComposeV3 { format, args, out };
    op.update(b.e);
    Box::new(op)
}

impl StringComposeV3 {
    fn update(&self, e: &mut Engine) {
        let mut s = match e.get(self.format) {
            Value::Str(s) => s.to_string(),
            _ => String::new(),
        };
        for (i, &p) in self.args.iter().enumerate() {
            let key = format!("${}", (b'a' + i as u8) as char);
            // String.replace with a replacement string: "$$" inserts "$"
            let rep = js_string(e.get(p)).replace("$$", "$");
            s = s.replace(&key, &rep);
        }
        set_str(e, self.out, s);
    }
}

impl Op for StringComposeV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}

// --- StringNew2Old (legacy) ---

struct StringNew2Old {
    s: PortId,
    out: PortId,
}

pub fn string_new2old(b: &mut Builder) -> Box<dyn Op> {
    let s = b.in_string("String", "");
    let out = b.out_number("Result"); // outValue
    Box::new(StringNew2Old { s, out })
}

impl Op for StringNew2Old {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.s).clone();
        if !matches!(v, Value::Num(n) if n == 0.0) {
            e.set(self.out, v);
        }
    }
}

// --- SwitchStringBoolean (legacy) ---

struct SwitchStringBoolean {
    cond: PortId,
    t: PortId,
    f: PortId,
    out: PortId,
}

pub fn switch_string_boolean(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Boolean", false);
    let t = b.in_string("True", "Yes");
    let f = b.in_string("False", "No");
    let out = b.out_string("Result");
    let op = SwitchStringBoolean { cond, t, f, out };
    op.update(b.e);
    Box::new(op)
}

impl SwitchStringBoolean {
    fn update(&self, e: &mut Engine) {
        let src = if e.get(self.cond).truthy() { self.t } else { self.f };
        let v = e.get(src).clone();
        e.set(self.out, v);
    }
}

impl Op for SwitchStringBoolean {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}

// Ops.String.String_v3 ---------------------------------------------------------------------------

struct StringV3 {
    v: PortId,
    result: PortId,
}

pub fn string_v3(b: &mut Builder) -> Box<dyn Op> {
    Box::new(StringV3 { v: b.in_string("value", ""), result: b.out_string("String") })
}

impl Op for StringV3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.v).clone();
        e.set(self.result, v);
    }
}

/// Ops.String.StringToNumber
pub fn string_to_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", "0"), ON("Number", 0.0), ON("Not a number", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            c.setv(2, Value::Bool(false));
            let v = c.v(0);
            let n = match &v {
                Value::Str(s) => crate::ops::js::parse_float(s),
                Value::Num(n) => *n,
                _ => f64::NAN,
            };
            if n.is_nan() {
                c.setv(2, Value::Bool(true));
                c.set(1, 0.0);
                return;
            }
            c.set(1, n);
        }
    })
}

/// Ops.String.Uppercase_v2
pub fn uppercase_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), B("Capitalize", false), OS("Result")], false, |c, ev| {
        if let Ev::Change(_) = ev {
            let v = c.v(0);
            let s = match &v {
                Value::Num(n) => js_number_to_string(*n),
                v => v.as_str(),
            };
            let truthy = match &v {
                Value::Str(s) => !s.is_empty(),
                Value::Num(n) => *n != 0.0 && !n.is_nan(),
                Value::Bool(b) => *b,
                Value::None => false,
                _ => true,
            };
            let r = if !truthy {
                String::new()
            } else if c.b(1) {
                let mut ch = s.chars();
                match ch.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                    None => String::new(),
                }
            } else {
                s.to_uppercase()
            };
            c.setv(2, Value::Str(r.into()));
        }
    })
}

/// Ops.String.RandomString_v2 (Math.random)
pub fn random_string_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("chars", "cables"), F("Length", 10.0), T("Generate"), OS("Result")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Trigger(2)) {
            // Array.from(str): code points
            let chars: Vec<char> = c.s(0).chars().collect();
            let mut s = String::new();
            if !chars.is_empty() {
                let num = (chars.len() - 1) as f64;
                let len = c.limit("RandomString", c.n(1).abs(), MAX_TEXT);
                let mut i = 0.0;
                while i < len {
                    let k = (c.e.random.next() * num).round() as usize;
                    s.push(chars[k]);
                    i += 1.0;
                }
            }
            c.setv(3, Value::Str(s.into()));
        }
    })
}

thread_local! {
    static UUID_STATE: std::cell::Cell<u32> = const { std::cell::Cell::new(7654321) };
}

/// CABLES.uuid(): random ids that do not draw from Math.random (as on the reference page)
fn uuid() -> String {
    UUID_STATE.with(|st| {
        let next = || {
            let v = st.get().wrapping_mul(1664525).wrapping_add(1013904223);
            st.set(v);
            v as f64 / 4294967296.0
        };
        "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx"
            .chars()
            .map(|ch| match ch {
                'x' => std::char::from_digit((next() * 16.0) as u32, 16).unwrap(),
                'y' => std::char::from_digit(((next() * 16.0) as u32 & 0x3) | 0x8, 16).unwrap(),
                c => c,
            })
            .collect()
    })
}

/// Ops.String.UUID
pub fn uuid_op(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Generate"), OS("Id")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Trigger(0)) {
            c.setv(1, Value::Str(uuid().into()));
        }
    })
}

/// Ops.String.StringLength_v2 (UTF-16 code units, like String.length)
pub fn string_length_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), ON("Result", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            let l = match &v {
                Value::Str(s) => s.encode_utf16().count(),
                Value::Num(n) if *n != 0.0 && !n.is_nan() => js_number_to_string(*n).len(),
                Value::Bool(true) => 4,
                _ => 0,
            };
            c.set(1, l as f64);
        }
    })
}

/// Ops.String.StringOld2New (legacy)
pub fn string_old2new(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), OS("Result")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(1, v);
        }
    })
}

/// Ops.String.Split_v2 (legacy): an array of strings
pub fn split_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Input String", "1,2,3"), S("Separator", ","), B("Split Lines", false), OA("Result")], true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let s = c.s(0);
        if s.is_empty() {
            return;
        }
        let sep = if c.b(2) { "\n".to_string() } else { c.s(1).to_string() };
        // "abc".split("") splits into UTF-16 units; chars are close enough here
        let parts: Vec<String> = if sep.is_empty() { s.chars().map(|ch| ch.to_string()).collect() } else { s.split(sep.as_str()).map(String::from).collect() };
        c.setv(3, Value::Obj(Rc::new(StrArray(parts))));
    })
}

/// Ops.String.LeftPad_v2
pub fn left_pad_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Value", "1"), S("Char", "0"), F("Num", 4.0), OS("String")], true, |c, ev| {
        if !matches!(ev, Ev::Init | Ev::Change(0..=2)) {
            return;
        }
        let s = c.s(0);
        let ch = c.s(1);
        let n = c.limit("LeftPad", c.n(2), MAX_TEXT / ch.len().max(1) as f64);
        let mut pad = String::new();
        let mut i = 0.0;
        while i < n {
            pad.push_str(&ch);
            i += 1.0;
        }
        // pad.substring(0, pad.length - str.length) + str (UTF-16 lengths; a negative end is 0)
        let pad16: Vec<u16> = pad.encode_utf16().collect();
        let end = (pad16.len() as i64 - s.encode_utf16().count() as i64).clamp(0, pad16.len() as i64) as usize;
        let out = String::from_utf16_lossy(&pad16[..end]) + &s;
        c.setv(3, Value::Str(out.into()));
    })
}

/// Ops.String.GateString
pub fn gate_string(b: &mut Builder) -> Box<dyn Op> {
    let ports = [S("String In", "hello"), B("Pass Through", false), S("When False", "keep last string"), S("Custom Value", ""), OS("String Out")];
    func(b, &ports, false, |c, ev| {
        if !matches!(ev, Ev::Change(0..=3)) {
            return;
        }
        if c.b(1) {
            let v = c.v(0);
            c.setv(4, Value::Str("".into()));
            c.setv(4, v);
        } else if c.s(2) == "custom" {
            let v = c.v(3);
            c.setv(4, v);
        }
    })
}

/// Ops.String.OrString_v2: the first non-empty string
pub fn or_string_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "String ", Dir::In, Kind::String, 2);
    let out = b.out_string("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        if let Some(p) = o.multi.ports().iter().find(|p| truthy(e.get(**p))) {
            let v = e.get(*p).clone();
            e.set(o.outs[0], v);
        }
    })
}

/// Ops.String.SwitchStringMultiPort_v2
pub fn switch_string_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let (m, index, result, num) = switch_op(b, "Strings", Kind::String, "String");
    multi_op(m, vec![index], vec![result, num], switch_update)
}

/// Ops.String.Concat_v3
pub fn concat_v3(b: &mut Builder) -> Box<dyn Op> {
    let sep = b.in_string("Seperator", "None");
    let m = Multi::new(b, "Strings", Dir::In, Kind::String, 3);
    let out = b.out_string("String");
    let num = b.out_number("Num Strings");
    multi_op(m, vec![sep], vec![out, num], |o, e| {
        let sep = match e.get(o.extra[0]).as_str().as_str() {
            "None" => String::new(),
            "LineBreak" => "\n".into(),
            "Space" => " ".into(),
            s => s.to_string(),
        };
        let ports = o.multi.ports();
        let mut s = String::new();
        for (i, p) in ports.iter().enumerate() {
            // str += port.get() || ""
            let v = e.get(*p);
            if truthy(v) {
                s += &match v {
                    Value::Num(n) => crate::ops::js::js_number_to_string(*n),
                    v => v.as_str(),
                };
            }
            if i != ports.len() - 1 {
                s += &sep;
            }
        }
        e.set(o.outs[0], Value::Str(s.into()));
        e.set_num(o.outs[1], ports.len() as f64);
    })
}

// Ops.String.String_v2 / OrString ----------------------------------------------------------------

struct StringV2 {
    v: PortId,
    out: PortId,
}

pub fn string_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(StringV2 { v: b.in_string("value", ""), out: out_string(b, "String") })
}

impl Op for StringV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.v {
            let v = e.get(self.v).clone();
            e.set(self.out, v);
        }
    }
}

struct OrString {
    strs: Vec<PortId>,
    out: PortId,
}

pub fn or_string(b: &mut Builder) -> Box<dyn Op> {
    let strs = (1..=8).map(|i| b.in_string(&format!("String {}", i), "")).collect();
    Box::new(OrString { strs, out: out_string(b, "Result") })
}

impl Op for OrString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // str0 || str1 || ... || str7: the first truthy value, else the last one
        let last = *self.strs.last().unwrap();
        let p = self.strs.iter().copied().find(|&p| e.get(p).truthy()).unwrap_or(last);
        let v = e.get(p).clone();
        e.set(self.out, v);
    }
}

// Ops.String.SwitchString ------------------------------------------------------------------------

struct SwitchString {
    idx: PortId,
    result: PortId,
    values: Vec<PortId>,
}

pub fn switch_string(b: &mut Builder) -> Box<dyn Op> {
    let idx = b.in_float("Index", 0.0);
    let result = b.out_string("Result");
    let values = (0..10).map(|i| b.in_string(&format!("String {i}"), "")).collect();
    Box::new(SwitchString { idx, result, values })
}

impl Op for SwitchString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // valuePorts[idx] only exists for integer indices 0..9
        let i = e.num(self.idx);
        if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.values.len() {
            let v = e.get(self.values[i as usize]).clone();
            e.set(self.result, v);
        }
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.String.Concat_v2", concat_v2);
    r.insert("Ops.String.Concat_v3", concat_v3);
    r.insert("Ops.String.ConcatMulti_v2", concat_multi_v2);
    r.insert("Ops.String.GateString", gate_string);
    r.insert("Ops.String.LeftPad_v2", left_pad_v2);
    r.insert("Ops.String.NumberToString_v2", number_to_string_v2);
    r.insert("Ops.String.OrString_v2", or_string_v2);
    r.insert("Ops.String.OrString", or_string);
    r.insert("Ops.String.RandomString_v2", random_string_v2);
    r.insert("Ops.String.Split_v2", split_v2);
    r.insert("Ops.String.String_v2", string_v2);
    r.insert("Ops.String.String_v3", string_v3);
    r.insert("Ops.String.StringCompose_v3", string_compose_v3);
    r.insert("Ops.String.StringEditor", string_editor);
    r.insert("Ops.String.StringLength_v2", string_length_v2);
    r.insert("Ops.String.StringNew2Old", string_new2old);
    r.insert("Ops.String.StringOld2New", string_old2new);
    r.insert("Ops.String.StringToNumber", string_to_number);
    r.insert("Ops.String.SwitchString", switch_string);
    r.insert("Ops.String.SwitchStringBoolean", switch_string_boolean);
    r.insert("Ops.String.SwitchStringMultiPort_v2", switch_string_multi_port_v2);
    r.insert("Ops.String.Uppercase_v2", uppercase_v2);
    r.insert("Ops.String.UUID", uuid_op);
}
