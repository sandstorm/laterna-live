//! Ops.Array.Array1toX_v2

use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

pub fn array1_to_x_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [
        A("Array1x"), S("Format", "ABC"), S("A", "Input"), S("B", "0-1"), S("C", "0"), S("D", "0"),
        OA("Array3x"), ON("Total points", 0.0), ON("Array length", 0.0),
    ];
    // the op keeps one array and fills it in place: values of a longer earlier input stay where nothing overwrites
    let mut arr: Vec<f64> = vec![];
    func(b, &ports, false, move |c, ev| {
        if !matches!(ev, Ev::Change(_)) {
            return;
        }
        let Some(input) = c.arr(0) else {
            c.setv(6, Value::None);
            c.set(7, 0.0);
            c.set(8, 0.0);
            return;
        };
        let stride = c.s(1).encode_utf16().count().max(1);
        let num = input.len() * stride;
        arr.resize(num, f64::NAN);
        for (axis, port) in [2, 3, 4, 5].into_iter().enumerate() {
            if stride < 2 || (axis == 2 && stride < 3) || (axis == 3 && stride < 4) {
                continue;
            }
            let meth = c.s(port);
            let mut i = 0;
            while i < num {
                let k = i / stride;
                let v = match meth.as_str() {
                    "0" => 0.0,
                    "1" => 1.0,
                    "0-1" => i as f64 / num as f64,
                    "-1-1" => i as f64 / num as f64 * 2.0 - 1.0,
                    "Input" => input[k],
                    "index" => k as f64,
                    _ => {
                        i += stride;
                        continue;
                    }
                };
                arr[i + axis] = v;
                i += stride;
            }
        }
        c.set_arr(6, arr.clone());
        c.set(7, (num / stride) as f64);
        c.set(8, num as f64);
    })
}
