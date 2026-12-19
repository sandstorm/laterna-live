use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};

pub fn between_equals(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value", 2.0), F("Range 1", 1.0), F("Range 2", 3.0), ON("Result", 0.0)], true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0, 1, 2]) {
            let (v, a, z) = (c.n(0), c.n(1), c.n(2));
            c.set_bool(3, v >= js_min(a, z) && v <= js_max(a, z));
        }
    })
}
