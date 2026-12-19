use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::{groups, nums};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array4_to_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array"), OA("Result"), ON("Array length", 0.0)], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else {
            c.set_arr(1, vec![]);
            return c.set(2, 0.0);
        };
        let out: Vec<f64> = groups(&a, 4).flat_map(|g| [g[0], g[1], g[2]]).collect();
        let n = out.len();
        c.setv(1, Value::None);
        c.set_arr(1, out);
        c.set(2, n as f64);
    })
}
