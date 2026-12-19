use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Trigger.TriggerLimiter: passes a trigger at most every n ms (CABLES.now(): the patch clock in ms)
pub fn trigger_limiter(b: &mut Builder) -> Box<dyn Op> {
    let mut last = 0.0;
    func(b, &[T("In Trigger"), F("Milliseconds", 300.0), OT("Out Trigger"), ON("Progress", 0.0)], false, move |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let now = c.e.now * 1000.0;
        let ms = c.n(1);
        let prog = ((now - last) / ms).clamp(0.0, 1.0);
        c.set(3, if prog.is_nan() { 0.0 } else { prog });
        if now >= last + ms {
            last = now;
            c.trig(2);
        }
    })
}
