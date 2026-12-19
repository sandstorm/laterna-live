use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn delta(b: &mut Builder) -> Box<dyn Op> {
    let (mut old, mut first) = (0.0, true);
    func(b, &[F("Value", 0.0), B("Change Always", false), T("Reset"), ON("Delta", 0.0)], false, move |c, ev| match ev {
        Ev::Change(1) => {
            let p = c.port(0);
            c.e.ports[p].change_always = c.b(1);
        }
        Ev::Trigger(2) => first = true,
        Ev::Change(0) => {
            let v = c.n(0);
            let change = old - v;
            old = v;
            if first {
                first = false;
                return;
            }
            c.set(3, change);
        }
        _ => {}
    })
}
