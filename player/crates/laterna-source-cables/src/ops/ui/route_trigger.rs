use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Ui.Routing.RouteTrigger
pub fn route_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Trigger"), OT("Next")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            c.trig(1);
        }
    })
}
