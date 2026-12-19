use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Math.Accumulator: adds "Add to number" * multiplier per 100 ms of performance.now()
pub fn accumulator(b: &mut Builder) -> Box<dyn Op> {
    let mut last = b.e.now * 1000.0;
    let mut current = 0.0;
    let mut first = true;
    let ports = [T("Trigger in"), F("Add to number", 0.0), F("Multiplier to add number", 1.0), F("Default Value", 1.0), T("Set Default Value"), ON("Current value", 0.0)];
    func(b, &ports, false, move |c, ev| match ev {
        Ev::Trigger(4) => {
            current = c.n(3);
            c.set(5, current);
            first = true;
        }
        Ev::Trigger(0) => {
            let now = c.e.now * 1000.0;
            if !first {
                let diff = (now - last) / 100.0;
                current += c.n(1) * diff * c.n(2);
                c.set(5, current);
            }
            last = now;
            first = false;
        }
        _ => {}
    })
}
