use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;
use crate::ops::js::{js_at, js_min};

pub fn array4_get_numbers(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Index", 0.0), ON("X", 0.0), ON("Y", 0.0), ON("Z", 0.0), ON("W", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) { return; }
        let Some(a) = nums(c, 0) else {
            for k in 0..4 { c.set(2 + k, 0.0); }
            return;
        };
        let ind = js_min(a.len() as f64 - 4.0, c.n(1) * 4.0);
        if a.len() as f64 > ind + 3.0 {
            for k in 0..4 {
                match js_at(&a, ind + k as f64) {
                    Some(v) => c.set(2 + k, v),
                    None => c.setv(2 + k, Value::None),
                }
            }
        }
    })
}
