//! Ops.Array.Array3

use std::rc::Rc;
use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};

struct Array3 {
    num: PortId,
    xyz: [PortId; 3],
    arr: PortId,
    total: PortId,
    len: PortId,
}

pub fn array3(b: &mut Builder) -> Box<dyn Op> {
    let num = b.in_float("Num Triplets", 100.0);
    let xyz = [b.in_float("X", 0.0), b.in_float("Y", 0.0), b.in_float("Z", 0.0)];
    let arr = b.out_array("Array");
    let total = b.out_number("Total points");
    let len = b.out_number("Array length");
    let mut op = Array3 { num, xyz, arr, total, len };
    op.update(b.e);
    Box::new(op)
}

impl Array3 {
    fn update(&mut self, e: &mut Engine) {
        let num = e.limit("Array3", (e.num(self.num) * 3.0).floor().max(0.0), MAX_ELEMENTS);
        let [x, y, z] = self.xyz.map(|p| e.num(p));
        // the loop writes whole triplets, so a count that is not a multiple of 3 grows the array
        let n = num as usize;
        let mut arr = Vec::with_capacity(n + 2);
        let mut i = 0;
        while i < n {
            arr.extend([x, y, z]);
            i += 3;
        }
        e.set(self.arr, Value::Arr(Rc::new(arr)));
        e.set(self.total, Value::Num(num / 3.0));
        e.set(self.len, Value::Num(num));
    }
}

impl Op for Array3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}
