use crate::engine::{Builder, Op};
use crate::ops::array::util::nums;
use crate::ops::func::P::*;
use crate::ops::func::func;

pub fn array_merge_v3(b: &mut Builder) -> Box<dyn Op> {
    let ports = [A("Array 0"), A("Array 1"), A("Array 2"), A("Array 3"), A("Array 4"), A("Array 5"), A("Array 6"), A("Array 7"), OA("Result"), ON("Array length", 0.0)];
    func(b, &ports, false, |c, ev| {
        if !ev.changed(&[0, 1, 2, 3, 4, 5, 6, 7]) { return; }
        let out: Vec<f64> = (0..8).filter_map(|i| nums(c, i)).flat_map(|a| a.to_vec()).collect();
        let n = out.len();
        c.set_arr(8, out);
        c.set(9, n as f64);
    })
}
