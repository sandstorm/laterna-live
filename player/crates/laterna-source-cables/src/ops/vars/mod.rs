//! Ops.Vars.*: patch variables. The variable ops follow corelibs/vargetset (VarSetOpWrapper / VarGetOpWrapper); the
//! variables themselves live in the engine (`Engine::set_var_value`, `var_on`, "variablesChanged").

mod var_get;
mod var_get_array;
mod var_get_number;
mod var_get_object;
mod var_get_string;
mod var_get_texture;
mod var_set;
mod var_set_array;
mod var_set_number;
mod var_set_object;
mod var_set_string;
mod var_set_texture;
mod var_trigger_number;
mod var_type;

pub(crate) use var_type::out_string;

use crate::ops::Registry;
use var_get_array::{var_get_array, var_get_array_v2};
use var_get_number::var_get_number_v2;
use var_get_object::var_get_object_v2;
use var_get_string::var_get_string;
use var_get_texture::var_get_texture_v2;
use var_set_array::{var_set_array, var_set_array_v2};
use var_set_number::var_set_number_v2;
use var_set_object::var_set_object_v2;
use var_set_string::var_set_string_v2;
use var_set_texture::var_set_texture_v2;
use var_trigger_number::var_trigger_number;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Vars.VarGetArray_v2", var_get_array_v2);
    r.insert("Ops.Vars.VarGetArray", var_get_array);
    r.insert("Ops.Vars.VarGetNumber_v2", var_get_number_v2);
    r.insert("Ops.Vars.VarGetObject_v2", var_get_object_v2);
    r.insert("Ops.Vars.VarGetString", var_get_string);
    r.insert("Ops.Vars.VarGetTexture_v2", var_get_texture_v2);
    r.insert("Ops.Vars.VarSetArray_v2", var_set_array_v2);
    r.insert("Ops.Vars.VarSetArray", var_set_array);
    r.insert("Ops.Vars.VarSetNumber_v2", var_set_number_v2);
    r.insert("Ops.Vars.VarSetObject_v2", var_set_object_v2);
    r.insert("Ops.Vars.VarSetString_v2", var_set_string_v2);
    r.insert("Ops.Vars.VarSetTexture_v2", var_set_texture_v2);
    r.insert("Ops.Vars.VarTriggerNumber", var_trigger_number);
}
