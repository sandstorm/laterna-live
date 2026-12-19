use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Math.sign
fn js_sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { x } else { x.signum() }
}

pub fn butterfly_curve_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [F("Value", 0.0), F("Wave Amount", 2.0), F("Wave Frequency", 4.0), F("Power", 1.0), ON("X", 0.0), ON("Y", 0.0)];
    func(b, &ports, true, |c, ev| {
        if ev == Ev::Init || ev.changed(&[0, 1, 2, 3]) {
            let t = c.n(0);
            let mut r = t.cos().exp() - c.n(1) * (c.n(2) * t).cos() - (t / 12.0).sin().powf(5.0);
            r = js_sign(r) * r.abs().powf(c.n(3));
            c.set(4, t.sin() * r);
            c.set(5, t.cos() * r);
        }
    })
}
