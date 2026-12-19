use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn average_v2(b: &mut Builder) -> Box<dyn Op> {
    let mut has_value = false;
    func(b, &[F("number", 0.0), F("Smooth", 0.8), ON("result", 0.0)], false, move |c, ev| {
        if ev.changed(&[0]) {
            let value = c.n(0);
            if !has_value {
                has_value = true;
                c.set(2, value);
                return;
            }
            let amount = c.n(1);
            let r = c.n(2) * amount + value * (1.0 - amount);
            c.set(2, r);
        }
    })
}
