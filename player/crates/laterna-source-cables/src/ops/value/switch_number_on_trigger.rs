use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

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
