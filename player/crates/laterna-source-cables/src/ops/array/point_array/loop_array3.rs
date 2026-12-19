use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::{groups, nums};
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn loop_array3(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("Array in"), OA("Array out")], false, |c, ev| {
        if !ev.changed(&[0]) { return; }
        let Some(a) = nums(c, 0) else { return c.setv(1, Value::None) };
        let mut out: Vec<f64> = groups(&a, 3).flatten().collect();
        out.extend((0..3).map(|k| a.get(k).copied().unwrap_or(f64::NAN)));
        c.setv(1, Value::None);
        c.set_arr(1, out);
    })
}
