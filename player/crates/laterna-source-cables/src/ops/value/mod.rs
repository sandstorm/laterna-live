//! Ops.Value.*: the old namespace of number ops.

mod switch_number_on_trigger;
mod toggle_number;
mod trigger_on_change_number;
mod value_changed_trigger;
mod value_number;

use crate::ops::Registry;
use switch_number_on_trigger::switch_number_on_trigger;
use toggle_number::{number_switch_boolean, toggle_number};
use trigger_on_change_number::trigger_on_change_number;
use value_changed_trigger::value_changed_trigger;
use value_number::value_number;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Value.Number", value_number);
    r.insert("Ops.Value.NumberSwitchBoolean", number_switch_boolean);
    r.insert("Ops.Value.SwitchNumberOnTrigger", switch_number_on_trigger);
    r.insert("Ops.Value.ToggleNumber", toggle_number);
    r.insert("Ops.Value.TriggerOnChangeNumber", trigger_on_change_number);
    r.insert("Ops.Value.ValueChangedTrigger", value_changed_trigger);
}
