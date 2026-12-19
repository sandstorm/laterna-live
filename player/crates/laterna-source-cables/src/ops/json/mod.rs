//! Ops.Json.*: objects (parsed JSON) and their values.

mod json_values;
mod object_get;
mod parse_object;
mod switch_object;

use crate::ops::Registry;
use object_get::{object_get_number_v2, object_get_object_v2, object_get_string};
use parse_object::parse_object_v2;
use switch_object::switch_object;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Json.ObjectGetNumber_v2", object_get_number_v2);
    r.insert("Ops.Json.ObjectGetObject_v2", object_get_object_v2);
    r.insert("Ops.Json.ObjectGetString", object_get_string);
    r.insert("Ops.Json.ParseObject_v2", parse_object_v2);
    r.insert("Ops.Json.SwitchObject", switch_object);
}
