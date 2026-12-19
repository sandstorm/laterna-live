use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array3_to_2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array3x"), OA("Array2x")], false, |c, ev| {
        if !ev.changed(&[0]) {
            return;
        }
        let Some(a) = nums(c, 0) else { return };
        if a.len() % 3 != 0 {
            return;
        }
        let out = a.chunks(3).flat_map(|t| [t[0], t[1]]).collect();
        c.setv(1, Value::None);
        c.set_arr(1, out);
    })
}
