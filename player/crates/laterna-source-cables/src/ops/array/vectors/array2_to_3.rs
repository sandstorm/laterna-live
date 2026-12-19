use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array2_to_3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array2x"), OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(1, Value::None) };
        if a.len() % 2 != 0 {
            c.setv(1, Value::None);
            c.set(2, 0.0);
            return c.set(3, 0.0);
        }
        let out: Vec<f64> = a.chunks(2).flat_map(|p| [p[0], p[1], 0.0]).collect();
        let n = out.len();
        c.set_arr(1, out);
        c.set(2, n as f64 / 3.0);
        c.set(3, n as f64);
    })
}
