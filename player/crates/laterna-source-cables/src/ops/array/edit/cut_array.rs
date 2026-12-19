use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;
use crate::ops::js::js_at;

pub fn cut_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Source Array"), F("Remove from Start", 0.0), F("Remove From End", 0.0), OA("Cut Array"), ON("Array Length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let Some(a) = nums(c, 0) else {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        };
        let (start, end) = (c.n(1).max(0.0), c.n(2).max(0.0));
        let mut out = vec![];
        let mut i = start;
        while i < a.len() as f64 - end {
            out.push(js_at(&a, i).unwrap_or(f64::NAN));
            i += 1.0;
        }
        let n = out.len();
        c.setv(3, Value::None);
        c.set_arr(3, out);
        c.set(4, n as f64);
    })
}
