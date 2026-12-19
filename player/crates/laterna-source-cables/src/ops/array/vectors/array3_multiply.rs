use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::{groups, nums};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array3_multiply(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array3x"), F("Mul X", 1.0), F("Mul Y", 1.0), F("Mul Z", 1.0), OA("Result")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3]) { return; }
        match nums(c, 0) {
            Some(a) => {
                let m = [c.n(1), c.n(2), c.n(3)];
                c.set_arr(4, groups(&a, 3).flat_map(|g| [g[0] * m[0], g[1] * m[1], g[2] * m[2]]).collect());
            }
            None => c.setv(4, Value::None),
        }
    })
}
