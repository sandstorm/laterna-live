//! Ops.Number.*: number values, switches, presets and change triggers.

mod delayed_number;
mod integer;
mod number;
mod ordered_json;
mod preset;
mod previous_number_store;
mod route_number;
mod sum_multi_port;
mod switch_number;
mod switch_number_multi_port;
mod switch_number_on_trigger;
mod trigger_on_change_number;

pub(crate) use number::Number;

use crate::ops::Registry;
use delayed_number::delayed_number;
use integer::integer;
use number::number;
use preset::preset;
use previous_number_store::previous_number_store;
use route_number::route_number;
use sum_multi_port::sum_multi_port_v2;
use switch_number::switch_number;
use switch_number_multi_port::switch_number_multi_port_v2;
use switch_number_on_trigger::switch_number_on_trigger;
use trigger_on_change_number::trigger_on_change_number_v2;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Number.DelayedNumber", delayed_number);
    r.insert("Ops.Number.Integer", integer);
    r.insert("Ops.Number.Number", number);
    r.insert("Ops.Number.Preset", preset);
    r.insert("Ops.Number.PreviousNumberStore", previous_number_store);
    r.insert("Ops.Number.RouteNumber", route_number);
    r.insert("Ops.Number.SumMultiPort_v2", sum_multi_port_v2);
    r.insert("Ops.Number.SwitchNumber", switch_number);
    r.insert("Ops.Number.SwitchNumberMultiPort_v2", switch_number_multi_port_v2);
    r.insert("Ops.Number.SwitchNumberOnTrigger", switch_number_on_trigger);
    r.insert("Ops.Number.TriggerOnChangeNumber_v2", trigger_on_change_number_v2);
}
