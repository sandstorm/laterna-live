use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.String.StringOld2New (legacy)
pub fn string_old2new(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("String", ""), OS("Result")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(1, v);
        }
    })
}
