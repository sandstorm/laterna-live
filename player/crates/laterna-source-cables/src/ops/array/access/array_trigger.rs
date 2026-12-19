use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn array_trigger(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Exec"), A("Array"), OT("Trigger out"), OA("Result")], false, |c, ev| {
        if ev == Ev::Trigger(0) {
            let v = c.v(1);
            c.setv(3, v);
            c.trig(2);
        }
    })
}
