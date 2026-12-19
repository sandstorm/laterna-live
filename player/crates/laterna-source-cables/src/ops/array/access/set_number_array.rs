use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::js_store;

pub fn set_number_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("exe"), A("array"), F("index", 0.0), F("value", 0.0), OT("Next"), OA("values")], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let Some(a) = nums(c, 1) else { return c.setv(5, Value::None) };
        let mut v = a.to_vec();
        js_store(&mut v, c.n(2).floor(), c.n(3));
        c.set_arr(5, v);
        c.trig(4);
    })
}
