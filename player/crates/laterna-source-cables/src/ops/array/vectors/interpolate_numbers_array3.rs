use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Cx, func};
use crate::ops::js::js_at;

/// arr[i] as JavaScript arithmetic sees it: undefined -> NaN
fn at_nan(a: &[f64], i: f64) -> f64 {
    js_at(a, i).unwrap_or(f64::NAN)
}

/// a JavaScript number output set to arr[i]: undefined is null
fn set_at(c: &mut Cx, port: usize, a: &[f64], i: f64) {
    match js_at(a, i) {
        Some(v) => c.set(port, v),
        None => c.setv(port, Value::None),
    }
}

pub fn interpolate_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Index Position", 0.0), A("Array"), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let pos = c.n(0);
        let Some(a) = nums(c, 1) else { return };
        if pos < 0.0 { return; }
        let len = a.len() as f64;
        let max_idx = (len / 3.0 - 1.0).floor();
        if pos.floor() == max_idx {
            for k in 0..3 { set_at(c, 2 + k, &a, len - 3.0 + k as f64); }
            return;
        }
        let fr = pos - pos.floor();
        let i = (pos.floor() * 3.0) % len;
        for k in 0..3 {
            let (v, v2) = (at_nan(&a, i + k as f64), at_nan(&a, i + 3.0 + k as f64));
            c.set(2 + k, v + (v2 - v) * fr);
        }
    })
}
