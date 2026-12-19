//! Ops.Value.*: the old namespace of number ops.

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::number::Number;
use crate::ops::trigger::TriggerOnChange;

/// Ops.Value.SwitchNumberOnTrigger (legacy): "Trigger i" sets Value to "Value i"; Value starts as the
/// "Default Value" string
pub fn switch_number_on_trigger(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        ON("Value", 0.0), ON("Last Value", 0.0), OT("Triggered"),
        T("Trigger 0"), F("Value 0", 0.0), T("Trigger 1"), F("Value 1", 0.0), T("Trigger 2"), F("Value 2", 0.0), T("Trigger 3"), F("Value 3", 0.0),
        T("Trigger 4"), F("Value 4", 0.0), T("Trigger 5"), F("Value 5", 0.0), T("Trigger 6"), F("Value 6", 0.0), T("Trigger 7"), F("Value 7", 0.0),
        S("Default Value", ""),
    ];
    func(b, &ports, true, |c, ev| match ev {
        Ev::Init => {
            let d = c.v(19);
            c.setv(0, d.clone());
            c.setv(1, d);
        }
        Ev::Change(19) => {
            let (v, d) = (c.v(0), c.v(19));
            c.setv(1, v);
            c.setv(0, d);
        }
        Ev::Trigger(i) if (3..19).contains(&i) && (i - 3) % 2 == 0 => {
            let (v, n) = (c.v(0), c.v(i + 1));
            c.setv(1, v);
            c.setv(0, n);
            c.trig(2);
        }
        _ => {}
    })
}

/// Ops.Value.ValueChangedTrigger (legacy): on Execute, triggers once if Value changed since
pub fn value_changed_trigger(b: &mut Builder) -> Box<dyn Op> {
    let mut changed = false;
    func(b, &[F("Value", 0.0), T("Execute"), OT("trigger")], false, move |c, ev| match ev {
        Ev::Change(0) => changed = true,
        Ev::Trigger(1) if changed => {
            changed = false;
            c.trig(2);
        }
        _ => {}
    })
}

// Ops.Value.ToggleNumber / NumberSwitchBoolean (old ops): bool ? a : b, no exec in the constructor

struct SwitchNumber {
    cond: PortId,
    on_true: PortId,
    on_false: PortId,
    out: PortId,
}

impl Op for SwitchNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = if e.bool(self.cond) { e.num(self.on_true) } else { e.num(self.on_false) };
        e.set_num(self.out, v);
    }
}

pub fn toggle_number(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Use Value 1", false);
    let on_false = b.in_float("Value 0", 0.0);
    let on_true = b.in_float("Value 1", 1.0);
    Box::new(SwitchNumber { cond, on_true, on_false, out: b.out_number("Out Value") })
}

pub fn number_switch_boolean(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Boolean", false);
    let on_true = b.in_float("Value true", 1.0);
    let on_false = b.in_float("Value false", 0.0);
    Box::new(SwitchNumber { cond, on_true, on_false, out: b.out_number("Result") })
}

pub fn trigger_on_change_number(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_float("Value", 0.0);
    Box::new(TriggerOnChange { input, next: b.out_trigger("Next"), out: b.out_number("Number") })
}

/// Ops.Value.Number (old name of Ops.Number.Number)
pub fn value_number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Number { v: b.in_float("value", 0.0), out: b.out_number("result") })
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Value.Number", value_number);
    r.insert("Ops.Value.NumberSwitchBoolean", number_switch_boolean);
    r.insert("Ops.Value.SwitchNumberOnTrigger", switch_number_on_trigger);
    r.insert("Ops.Value.ToggleNumber", toggle_number);
    r.insert("Ops.Value.TriggerOnChangeNumber", trigger_on_change_number);
    r.insert("Ops.Value.ValueChangedTrigger", value_changed_trigger);
}
