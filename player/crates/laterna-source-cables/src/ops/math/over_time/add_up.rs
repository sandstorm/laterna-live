use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn add_up(b: &mut Builder) -> Box<dyn Op> {
    let mut value = 0.0;
    func(b, &[F("Number", 0.0), T("Add"), T("Reset"), ON("Result", 0.0)], false, move |c, ev| match ev {
        Ev::Trigger(1) => {
            value += c.n(0);
            c.set(3, value);
        }
        Ev::Trigger(2) => {
            value = 0.0;
            c.set(3, value);
        }
        _ => {}
    })
}
