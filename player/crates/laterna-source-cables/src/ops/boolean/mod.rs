//! Ops.Boolean.*: boolean logic, toggles and edge triggers.

mod and;
mod bool_by_trigger;
mod bool_in;
mod bool_num;

mod bool_to_number;
mod bool_to_string;
mod if_false_then;
mod if_true_then;
mod mono_flop;
mod not;
mod or;
mod or_number;
mod toggle_bool;
mod toggle_bool_value;
mod trigger_boolean;
mod trigger_changed;
mod trigger_on_change_boolean;

pub(crate) use bool_in::BoolIn;
pub(crate) use bool_num::bool_num;

use crate::ops::Registry;
use and::{and_v2, bool_and};
use bool_by_trigger::bool_by_trigger;
use bool_to_number::{bool_to_number, bool_to_number_v2};
use bool_to_string::bool_to_string;
use if_false_then::{if_false_then, if_false_then_v2};
use if_true_then::if_true_then_v2;
use mono_flop::mono_flop;
use not::not;
use or::{bool_or, or_v2};
use or_number::{or_number, or_number_v3};
use toggle_bool::{toggle_bool, toggle_bool_v2};
use toggle_bool_value::toggle_bool_value;
use trigger_boolean::trigger_boolean;
use trigger_changed::{trigger_changed_false, trigger_changed_true};
use trigger_on_change_boolean::trigger_on_change_boolean;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Boolean.And_v2", and_v2);
    r.insert("Ops.Boolean.And", bool_and);
    r.insert("Ops.Boolean.BoolByTrigger", bool_by_trigger);
    r.insert("Ops.Boolean.BoolToNumber_v2", bool_to_number_v2);
    r.insert("Ops.Boolean.BoolToNumber", bool_to_number);
    r.insert("Ops.Boolean.BoolToString", bool_to_string);
    r.insert("Ops.Boolean.IfFalseThen_v2", if_false_then_v2);
    r.insert("Ops.Boolean.IfFalseThen", if_false_then);
    r.insert("Ops.Boolean.IfTrueThen_v2", if_true_then_v2);
    r.insert("Ops.Boolean.MonoFlop", mono_flop);
    r.insert("Ops.Boolean.Not", not);
    r.insert("Ops.Boolean.Or_v2", or_v2);
    r.insert("Ops.Boolean.Or", bool_or);
    r.insert("Ops.Boolean.OrNumber_v3", or_number_v3);
    r.insert("Ops.Boolean.OrNumber", or_number);
    r.insert("Ops.Boolean.ToggleBool_v2", toggle_bool_v2);
    r.insert("Ops.Boolean.ToggleBool", toggle_bool);
    r.insert("Ops.Boolean.ToggleBoolValue", toggle_bool_value);
    r.insert("Ops.Boolean.TriggerBoolean", trigger_boolean);
    r.insert("Ops.Boolean.TriggerChangedFalse", trigger_changed_false);
    r.insert("Ops.Boolean.TriggerChangedTrue", trigger_changed_true);
    r.insert("Ops.Boolean.TriggerOnChangeBoolean", trigger_on_change_boolean);
}
