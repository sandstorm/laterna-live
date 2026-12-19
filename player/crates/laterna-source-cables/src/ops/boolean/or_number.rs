use crate::engine::{Builder, Dir, Kind, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::multiport::{Multi, multi_op, truthy};

/// Ops.Boolean.OrNumber
pub fn or_number(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Number", 0.0), F("Or", 1.0), ON("Result", 0.0)], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Change(_)) {
            let n = c.n(0);
            let v = if n == 0.0 || n.is_nan() { c.v(1) } else { c.v(0) };
            c.setv(2, v);
        }
    })
}

/// Ops.Boolean.OrNumber_v3: the first truthy number (nothing set when there is none)
pub fn or_number_v3(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Number ", Dir::In, Kind::Value, 2);
    let out = b.out_number("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        if let Some(p) = o.multi.ports().iter().find(|p| truthy(e.get(**p))) {
            let v = e.get(*p).clone();
            e.set(o.outs[0], v);
        }
    })
}
