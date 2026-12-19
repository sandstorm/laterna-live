use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::js_store;

pub fn set_numbers_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), A("array"), F("index", 0.0), F("Value 1", 0.0), F("Value 2", 0.0), F("Value 3", 0.0), OA("values")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(a) = nums(c, 1) else { return };
        let mut v = a.to_vec();
        let idx = 3.0 * c.n(2).floor().abs();
        for k in 0..3 {
            js_store(&mut v, idx + k as f64, c.n(3 + k));
        }
        c.setv(6, Value::None);
        c.set_arr(6, v);
    })
}
