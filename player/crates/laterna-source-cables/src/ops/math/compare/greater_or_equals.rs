use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn greater_or_equals(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[ON("result", 0.0), F("number1", 0.0), F("number2", 0.0)], false, |c, ev| {
        if matches!(ev, Ev::Change(1 | 2) | Ev::Link(1 | 2)) {
            let r = c.n(1) >= c.n(2);
            c.set_bool(0, r);
        }
    })
}
