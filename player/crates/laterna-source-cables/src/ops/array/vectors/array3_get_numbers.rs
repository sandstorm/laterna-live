//! Ops.Array.Array3GetNumbers

use crate::engine::{Builder, Engine, Op, PortId, Value};

struct Array3GetNumbers {
    arr: PortId,
    index: PortId,
    out: [PortId; 3],
}

pub fn array3_get_numbers(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Array3GetNumbers {
        arr: b.in_array("Array"),
        index: b.in_float("Index", 0.0),
        out: [b.out_number("X"), b.out_number("Y"), b.out_number("Z")],
    })
}

impl Op for Array3GetNumbers {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else {
            for o in self.out {
                e.set_num(o, 0.0);
            }
            return;
        };
        // Math.min(arr.length - 3, index * 3), NaN-propagating like JavaScript
        let want = e.num(self.index) * 3.0;
        let last = arr.len() as f64 - 3.0;
        let ind = if want.is_nan() { f64::NAN } else { want.min(last) };
        for (k, o) in self.out.into_iter().enumerate() {
            let i = ind + k as f64;
            // arr[i] is undefined for fractional, negative or out of range indices
            let v = if i.fract() == 0.0 && i >= 0.0 && i < arr.len() as f64 { Value::Num(arr[i as usize]) } else { Value::None };
            e.set(o, v);
        }
    }
}
