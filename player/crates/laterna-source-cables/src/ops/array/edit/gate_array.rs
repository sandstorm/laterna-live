use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn gate_array_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), B("Pass Through", true), S("When False", "keep last array"), OA("Array Out")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        if c.b(1) {
            match nums(c, 0) {
                Some(a) => c.set_arr(3, a.to_vec()),
                None => c.setv(3, Value::None),
            }
        } else if c.s(2) == "null" {
            c.setv(3, Value::None);
        }
    })
}
