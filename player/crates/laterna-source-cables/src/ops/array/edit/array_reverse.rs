use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_reverse(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Input"), B("Active", true), OA("Result")], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            if let Some(a) = nums(c, 0) {
                let mut v = a.to_vec();
                if c.b(1) {
                    v.reverse();
                }
                c.set_arr(2, v);
            }
        }
    })
}
