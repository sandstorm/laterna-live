use std::rc::Rc;
use crate::engine::{Builder, Op, Value};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_pack3_simple(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array 1"), A("Array 2"), A("Array 3"), OA("Array out"), ON("Num Points", 0.0), ON("Array length", 0.0)];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) { return; }
        let arrs = [nums(c, 0), nums(c, 1), nums(c, 2)];
        if arrs.iter().all(|a| a.is_none()) {
            c.setv(3, Value::None);
            return c.set(4, 0.0);
        }
        let len = arrs.iter().flatten().next().map_or(0, |a| a.len());
        let zeros = Rc::new(vec![0.0; len]);
        let [a1, a2, a3] = arrs.map(|a| a.unwrap_or_else(|| zeros.clone()));
        if a1.len() != a2.len() || a2.len() != a3.len() { return; }
        let out: Vec<f64> = (0..a1.len()).flat_map(|i| [a1[i], a2[i], a3[i]]).collect();
        let n = out.len();
        c.set_arr(3, out);
        c.set(4, n as f64 / 3.0);
        c.set(5, n as f64);
    })
}
