use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Trigger.TriggerOnChangeArray
pub fn trigger_on_change_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OT("Changed"), OA("Result")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(2, v);
            c.trig(1);
        }
    })
}
