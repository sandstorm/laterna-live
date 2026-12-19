use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_sum_previous(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), F("Padding", 0.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let a = match nums(c, 0) {
            Some(a) if !a.is_empty() => a,
            _ => return c.setv(2, Value::None),
        };
        let pad = c.n(1);
        let mut out = vec![a[0]];
        for i in 1..a.len() {
            out.push(out[i - 1] + a[i] + pad);
        }
        c.set_arr(2, out);
    })
}
