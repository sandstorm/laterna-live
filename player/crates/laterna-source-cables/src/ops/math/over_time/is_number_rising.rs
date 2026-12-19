use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn is_number_rising(b: &mut Builder) -> Box<dyn Op> {
    let mut last = 0.0;
    func(b, &[F("Number", 0.0), ON("Rising", 0.0)], false, move |c, ev| {
        if ev.changed(&[0]) {
            let v = c.n(0);
            c.set_bool(1, v > last);
            last = v;
        }
    })
}
