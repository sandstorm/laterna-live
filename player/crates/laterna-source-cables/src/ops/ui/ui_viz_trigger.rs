use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Ui.VizTrigger: counts triggers and passes them on (the count overlay is editor-only)
pub fn ui_viz_trigger(b: &mut Builder) -> Box<dyn Op> {
    let mut count = 0.0;
    func(b, &[T("Trigger"), T("Reset"), B("Count Overlay", true), ON("Count", 0.0), OT("Next")], false, move |c, ev| match ev {
        Ev::Trigger(0) => {
            count += 1.0;
            c.set(3, count);
            c.trig(4);
        }
        Ev::Trigger(1) => {
            count = 0.0;
            c.set(3, 0.0);
        }
        _ => {}
    })
}
