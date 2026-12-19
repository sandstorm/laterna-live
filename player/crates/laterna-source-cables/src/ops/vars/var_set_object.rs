//! Object variables (VarSetObject_v2 / VarGetObject_v2), VarSetArray_v2, texture variables, and the
//! JSON object ops. A JSON object travels as `Value::Obj(Rc<serde_json::Value>)`.

use crate::engine::{Builder, Op};
use super::var_set::var_set;
use super::var_type::VarType;

pub fn var_set_object_v2(b: &mut Builder) -> Box<dyn Op> {
    var_set(b, VarType::Object)
}
