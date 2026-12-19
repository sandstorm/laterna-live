use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::{js_max, js_min};

pub fn array_smooth_step(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array In"), F("Min", 0.0), F("Max", 1.0), OA("Array out")], true, |c, ev| match ev {
        Ev::Init => c.set_arr(3, vec![]),
        Ev::Change(0..=2) => {
            let Some(a) = nums(c, 0) else { return };
            let (lo, hi) = (c.n(1), c.n(2));
            let out = a.iter().map(|v| { let x = js_max(0.0, js_min(1.0, (v - lo) / (hi - lo))); x * x * (3.0 - 2.0 * x) }).collect();
            c.setv(3, Value::None);
            c.set_arr(3, out);
        }
        _ => {}
    })
}
