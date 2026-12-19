use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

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
