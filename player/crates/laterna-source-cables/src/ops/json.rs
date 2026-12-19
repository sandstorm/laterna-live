//! Ops.Json.*: objects (parsed JSON) and their values.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::js::parse_float;
use crate::ops::vars::out_string;
use serde_json::Value as Json;
use std::rc::Rc;

fn json_of(v: &Value) -> Option<Rc<Json>> {
    match v {
        Value::Obj(o) => o.clone().downcast::<Json>().ok(),
        _ => None,
    }
}

/// data.get()[key]: None for undefined
fn json_member(d: &Json, key: &str) -> Option<Json> {
    match d {
        Json::Object(m) => m.get(key).cloned(),
        Json::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i).cloned()),
        _ => None,
    }
}

/// String(value) as JavaScript would print it
fn json_js_string(v: &Json) -> String {
    match v {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) => Value::Num(n.as_f64().unwrap_or(f64::NAN)).as_str(),
        Json::String(s) => s.clone(),
        Json::Array(a) => a
            .iter()
            .map(|x| if x.is_null() { String::new() } else { json_js_string(x) })
            .collect::<Vec<_>>()
            .join(","),
        Json::Object(_) => "[object Object]".into(),
    }
}

// Ops.Json.ParseObject_v2 (needed as a source for the object ops) --------------------------------

struct ParseObject {
    s: PortId,
    out: PortId,
    valid: PortId,
}

pub fn parse_object_v2(b: &mut Builder) -> Box<dyn Op> {
    let s = b.in_string("JSON String", "{}");
    let out = b.out_object("Result");
    let valid = b.out_number("Valid");
    let op = ParseObject { s, out, valid };
    op.parse(b.e);
    Box::new(op)
}

impl ParseObject {
    fn parse(&self, e: &mut Engine) {
        let s = e.get(self.s).clone();
        if !s.truthy() {
            e.set(self.out, Value::None);
            e.set(self.valid, Value::Num(0.0));
            return;
        }
        match serde_json::from_str::<Json>(&s.as_str()) {
            Ok(j) => {
                let v = if j.is_null() { Value::None } else { Value::Obj(Rc::new(j)) };
                e.set(self.out, v);
                e.set(self.valid, Value::Num(1.0));
            }
            Err(_) => e.set(self.valid, Value::Num(0.0)),
        }
    }
}

impl Op for ParseObject {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.s {
            self.parse(e);
        }
    }
}

// Ops.Json.ObjectGetNumber_v2 / ObjectGetObject_v2 / ObjectGetString ------------------------------

#[derive(Clone, Copy, PartialEq)]
enum ObjGet {
    Number,
    Object,
    String,
}

struct ObjectGet {
    kind: ObjGet,
    data: PortId,
    key: PortId,
    result: PortId,
    found: Option<PortId>,
}

fn object_get(b: &mut Builder, kind: ObjGet) -> Box<dyn Op> {
    let data = b.in_object(match kind {
        ObjGet::String => "data",
        ObjGet::Object => "Object",
        ObjGet::Number => "Data",
    });
    let key = b.in_string("Key", "");
    let (result, found) = match kind {
        ObjGet::Number => {
            let r = b.out_number("Result");
            (r, Some(b.out_number("Found")))
        }
        ObjGet::Object => (b.out_object("Result"), None),
        ObjGet::String => (out_string(b, "Result"), None),
    };
    b.change_always(data);
    Box::new(ObjectGet { kind, data, key, result, found })
}

pub fn object_get_number_v2(b: &mut Builder) -> Box<dyn Op> {
    object_get(b, ObjGet::Number)
}

pub fn object_get_object_v2(b: &mut Builder) -> Box<dyn Op> {
    object_get(b, ObjGet::Object)
}

pub fn object_get_string(b: &mut Builder) -> Box<dyn Op> {
    object_get(b, ObjGet::String)
}

impl ObjectGet {
    fn exec(&self, e: &mut Engine) {
        let d = e.get(self.data).clone();
        let key = e.get(self.key).as_str();
        // None: no data; Some(None): key undefined
        let val = if d.truthy() { Some(json_of(&d).and_then(|j| json_member(&j, &key))) } else { None };
        match self.kind {
            ObjGet::Number => {
                let (n, f) = match &val {
                    None => (0.0, 0.0),
                    Some(None) => (f64::NAN, 0.0),
                    Some(Some(v)) => (parse_float(&json_js_string(v)), 1.0),
                };
                e.set(self.result, Value::Num(n));
                if let Some(found) = self.found {
                    e.set(found, Value::Num(f));
                }
            }
            ObjGet::Object => {
                let v = match val {
                    Some(Some(Json::String(s))) => Value::Str(s.as_str().into()),
                    Some(Some(Json::Number(n))) => Value::Num(n.as_f64().unwrap_or(f64::NAN)),
                    Some(Some(Json::Bool(b))) => Value::Bool(b),
                    Some(Some(Json::Null)) | Some(None) | None => Value::None,
                    Some(Some(j)) => Value::Obj(Rc::new(j)),
                };
                e.set(self.result, v);
            }
            ObjGet::String => {
                let v = match val {
                    Some(Some(v)) if !v.is_null() => Value::Str(json_js_string(&v).into()),
                    _ => Value::None,
                };
                e.set(self.result, v);
            }
        }
    }
}

impl Op for ObjectGet {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.data || p == self.key {
            self.exec(e);
        }
    }
}

// Ops.Json.SwitchObject --------------------------------------------------------------------------

struct SwitchObject {
    index: PortId,
    out: PortId,
    ports: Vec<PortId>,
}

pub fn switch_object(b: &mut Builder) -> Box<dyn Op> {
    let index = b.in_float("Object Index", 0.0);
    let out = b.out_object("object out");
    let ports = (0..8).map(|i| b.in_object(&format!("object port {i}"))).collect();
    Box::new(SwitchObject { index, out, ports })
}

impl SwitchObject {
    fn index_changed(&self, e: &mut Engine) {
        let i = e.num(self.index).floor().max(0.0).min(7.0) as usize;
        let v = e.get(self.ports[i]).clone();
        e.set(self.out, v);
    }
}

impl Op for SwitchObject {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.index {
            self.index_changed(e);
        } else if let Some(i) = self.ports.iter().position(|q| *q == p) {
            // `this.inputNum != inIndex.get()`
            if i as f64 == e.num(self.index) {
                let v = e.get(p).clone();
                e.set(self.out, v);
            }
        }
    }
    fn patch_loaded(&mut self, e: &mut Engine) {
        self.index_changed(e);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Json.ObjectGetNumber_v2", object_get_number_v2);
    r.insert("Ops.Json.ObjectGetObject_v2", object_get_object_v2);
    r.insert("Ops.Json.ObjectGetString", object_get_string);
    r.insert("Ops.Json.ParseObject_v2", parse_object_v2);
    r.insert("Ops.Json.SwitchObject", switch_object);
}
