//! JSON values on ports: objects, their members, JavaScript String() of them.

use std::rc::Rc;
use serde_json::Value as Json;
use crate::engine::Value;

pub(super) fn json_of(v: &Value) -> Option<Rc<Json>> {
    match v {
        Value::Obj(o) => o.clone().downcast::<Json>().ok(),
        _ => None,
    }
}

/// data.get()[key]: None for undefined
pub(super) fn json_member(d: &Json, key: &str) -> Option<Json> {
    match d {
        Json::Object(m) => m.get(key).cloned(),
        Json::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i).cloned()),
        _ => None,
    }
}

/// String(value) as JavaScript would print it
pub(super) fn json_js_string(v: &Json) -> String {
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
