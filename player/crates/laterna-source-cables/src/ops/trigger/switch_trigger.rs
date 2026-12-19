use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Trigger.SwitchTrigger: passes "Trigger in <Trigger Index>" through
pub fn switch_trigger(b: &mut Builder) -> Box<dyn Op> {
    let names: Vec<&'static str> = (0..16).map(|i| &*Box::leak(format!("Trigger in {}", i).into_boxed_str())).collect();
    // creation order: index, "Trigger out", then the 16 inputs
    let mut ports = vec![F("Trigger Index", 0.0), OT("Trigger out")];
    ports.extend(names.iter().map(|n| T(n)));
    func(b, &ports, false, |c, ev| {
        if let Ev::Trigger(i) = ev {
            // Math.min(Math.max(inIndex.get(), 0), 15) (inInt: an integer)
            let index = c.n(0).max(0.0).min(15.0);
            if (i - 2) as f64 == index {
                c.trig(1);
            }
        }
    })
}
