use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn flatten_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Result")], false, |c, ev| {
        if ev.changed(&[0]) {
            c.setv(1, Value::None);
            if let Some(a) = nums(c, 0) {
                c.set_arr(1, a.to_vec());
            }
        }
    })
}
