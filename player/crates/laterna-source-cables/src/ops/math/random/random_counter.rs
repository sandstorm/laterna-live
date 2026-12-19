use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn random_counter_v4(b: &mut Builder) -> Box<dyn Op> {
    let mut v = 0.0;
    func(b, &[T("Count"), F("Step Min", 0.5), F("Step Max", 1.0), ON("Result", 0.0)], false, move |c, ev| {
        if ev == Ev::Trigger(0) {
            c.e.random_seed = 0.0;
            let r = c.e.seeded_random() * (c.n(2) - c.n(1)) + c.n(1);
            if c.e.seeded_random() > 0.5 { v += r } else { v -= r }
            c.set(3, v);
        }
    })
}
