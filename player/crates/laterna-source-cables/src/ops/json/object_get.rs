//! Ops.Json.ObjectGetNumber_v2 / ObjectGetObject_v2 / ObjectGetString

use std::rc::Rc;
use serde_json::Value as Json;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::parse_float;
use crate::ops::vars::out_string;
use super::json_values::{json_js_string, json_member, json_of};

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
