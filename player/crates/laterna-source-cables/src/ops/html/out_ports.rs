//! op.outString / op.outBoolNum as the HTML ops create them.

use crate::engine::{Builder, Kind, PortId, Value};

/// op.outString(name): a string out port, initially ""
pub(crate) fn out_string(b: &mut Builder, name: &str) -> PortId {
    let p = b.out_number(name);
    b.e.ports[p].kind = Kind::String;
    b.e.ports[p].value = Value::Str("".into());
    p
}

/// op.outBoolNum(name, v): booleans stored as 0/1
pub(crate) fn out_bool_num(b: &mut Builder, name: &str, v: bool) -> PortId {
    let p = b.out_number(name);
    b.e.ports[p].value = Value::Num(v as i32 as f64);
    p
}
