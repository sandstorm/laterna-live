use crate::engine::{Engine, PortId, Value};

pub(super) fn set_bool_num(e: &mut Engine, p: PortId, v: bool) {
    e.set_num(p, v as i32 as f64);
}

/// Sets one of the op's own in-ports from inside the op. The engine does not call back into an
/// op that is running, so the caller runs the onChange logic itself when this returns true
/// (port.set only fires onChange when the value changed).
pub(super) fn set_own_num(e: &mut Engine, p: PortId, v: f64) -> bool {
    let changed = match e.get(p) {
        Value::Num(o) => *o != v || v.is_nan(),
        Value::Bool(o) => (*o as i32 as f64) != v,
        _ => true,
    };
    e.ports[p].value = Value::Num(v);
    changed
}
