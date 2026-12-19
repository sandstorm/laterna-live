use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Trigger.TriggerCounterLoop (kept as written, including the branch that does nothing)
pub fn trigger_counter_loop(b: &mut Builder) -> Box<dyn Op> {
    let mut n = f64::NAN;
    let mut init = true;
    func(b, &[T("trigger in"), T("reset"), OT("trigger out"), ON("current count", 0.0), F("Loop min", 0.0), F("Loop max", 4.0)], true, move |c, ev| {
        let (min_raw, lo, hi) = (c.n(4), c.n(4).floor(), c.n(5).floor());
        match ev {
            Ev::Init if init => {
                init = false;
                n = lo;
            }
            Ev::Trigger(0) => {
                if lo < hi {
                    if n < lo || n >= hi {
                        n = min_raw;
                    } else {
                        n += 1.0;
                    }
                } else if lo > hi {
                    if n < hi {
                        n = lo;
                    } else if n > lo {
                    } else if n <= hi {
                        n = lo;
                    } else {
                        n -= 1.0;
                    }
                }
                c.set(3, n);
                c.trig(2);
            }
            Ev::Trigger(1) => {
                n = if lo != hi { lo } else { 0.0 };
                c.set(3, n);
            }
            _ => {}
        }
    })
}
