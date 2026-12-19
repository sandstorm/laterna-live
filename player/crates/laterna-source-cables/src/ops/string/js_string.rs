use crate::engine::{Engine, PortId, Value};
use crate::ops::js::js_number_to_string;

/// JavaScript String(v) for the values string ports carry.
pub(super) fn js_string(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        Value::Num(n) => js_number_to_string(*n),
        Value::Bool(b) => b.to_string(),
        Value::None => "null".into(),
        _ => String::new(),
    }
}

pub(super) fn set_str(e: &mut Engine, p: PortId, s: String) {
    e.set(p, Value::Str(s.into()));
}
