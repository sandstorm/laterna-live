use crate::engine::{Builder, Dir, Kind, PortId, Value};

/// op.inDropDown("Variable", [], "", true): a hidden string port; without the index port its
/// value stays the Port default 0.0 until the patch sets a name.
pub(super) fn var_name_port(b: &mut Builder) -> PortId {
    let p = b.in_string("Variable", "");
    b.e.ports[p].value = Value::Num(0.0);
    b.hide(p);
    p
}

/// op.outString(name): starts as ""
pub(crate) fn out_string(b: &mut Builder, name: &str) -> PortId {
    b.e.add_port(b.op, name, Dir::Out, Kind::String, Value::Str("".into()))
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum VarType {
    Number,
    String,
    Array,
    // --- vars2 ---
    Object,
    Texture,
}

/// JavaScript `v != 0` (loose) for the names the variable ops test.
pub(super) fn loose_ne_zero(v: &Value) -> bool {
    match v {
        Value::None => true, // null != 0
        _ => v.num() != 0.0,
    }
}
