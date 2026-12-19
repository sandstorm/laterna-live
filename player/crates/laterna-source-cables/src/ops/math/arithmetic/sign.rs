use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;
use crate::ops::js::{js_max, js_min, round_half_up};

pub fn sign(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Value", 0.0), B("Remove zero", false), ON("Result", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let val = c.n(0) * 999.0;
            let d = if !c.b(1) { round_half_up(js_max(js_min(val, 1.0), -1.0)) } else if val < 0.0 { -1.0 } else { 1.0 };
            c.set(2, d);
        }
    })
}
