//! String ops: Ops.String.NumberToString_v2, StringEditor, Concat_v2, ConcatMulti_v2,
//! StringCompose_v3 and the legacy StringNew2Old / SwitchStringBoolean.

use super::arrays::js_number_to_string;
use crate::engine::{Builder, Engine, Op, PortId, Value};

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
