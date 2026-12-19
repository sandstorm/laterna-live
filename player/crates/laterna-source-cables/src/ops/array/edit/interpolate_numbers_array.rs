use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn interpolate_numbers_array(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[F("Index Position", 0.0), A("Array"), ON("result", 0.0)], false, |c, ev| {
        if !ev.changed(&[0, 1]) {
            return;
        }
        let pos = c.n(0);
        let i = pos.floor();
        let fr = pos - i;
        let Some(a) = nums(c, 1) else { return };
        if i < 0.0 {
            return;
        }
        let i = i as usize;
        if i + 1 >= a.len() {
            match a.last() {
                Some(v) => c.set(2, *v),
                None => c.setv(2, Value::None),
            }
            return;
        }
        let x = a[i] + (a[i + 1] - a[i]) * fr;
        c.set(2, x);
    })
}
