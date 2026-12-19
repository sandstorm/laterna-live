use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_remove_falsy(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), B("Remove Falsy", true), OA("Result Array")], false, |c, ev| {
        if ev.changed(&[0, 1]) {
            let a = nums(c, 0).unwrap_or_default();
            let rm = c.b(1);
            c.set_arr(2, a.iter().copied().filter(|x| !rm || (*x != 0.0 && !x.is_nan())).collect());
        }
    })
}
