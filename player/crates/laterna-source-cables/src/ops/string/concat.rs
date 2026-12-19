//! Concat_v2

use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId, Value};
use crate::ops::js::js_number_to_string;
use crate::ops::multiport::{Multi, multi_op, truthy};
use super::js_string::{js_string, set_str};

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
                    Value::Num(n) => js_number_to_string(*n),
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
