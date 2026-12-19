use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Ui.Routing.RouteArray
pub fn route_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), OA("Array Out")], false, |c, ev| {
        if ev == Ev::Change(0) {
            let v = c.v(0);
            c.setv(1, v);
        }
    })
}
