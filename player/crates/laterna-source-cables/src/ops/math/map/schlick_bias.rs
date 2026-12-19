use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn schlick_bias(b: &mut Builder) -> Box<dyn Op> {
    let bias = |x: f64, b: f64| x / ((1.0 / b - 2.0) * (1.0 - x) + 1.0);
    func(b, &[F("Value", 0.0), F("Gain", 0.5), F("Bias", 0.5), ON("Result", 0.0)], false, move |c, ev| {
        if ev.changed(&[0, 1, 2]) {
            let (gain, x) = (c.n(1), c.n(0));
            let r = if x < 0.5 { bias(x * 2.0, gain) / 2.0 } else { bias(x * 2.0 - 1.0, 1.0 - gain) / 2.0 + 0.5 };
            c.set(3, r);
        }
    })
}
