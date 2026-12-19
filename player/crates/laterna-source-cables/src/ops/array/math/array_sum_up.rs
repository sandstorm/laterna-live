use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_sum_up(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), ON("Sum", 0.0)], false, |c, ev| {
        if ev.changed(&[0]) {
            let s = nums(c, 0).map_or(0.0, |a| a.iter().sum());
            c.set(1, s);
        }
    })
}
