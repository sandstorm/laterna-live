//! Ops.Array.ArrayUnpack3

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct ArrayUnpack3 {
    input: PortId,
    outs: [PortId; 3],
    len: PortId,
    showing_error: bool,
}

pub fn array_unpack3(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_array("Array in xyz");
    let outs = [b.out_array("Array 1 out"), b.out_array("Array 2 out"), b.out_array("Array 3 out")];
    let len = b.out_number("Array lengths");
    Box::new(ArrayUnpack3 { input, outs, len, showing_error: false })
}

impl Op for ArrayUnpack3 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(a) = e.get(self.input).clone() else {
            e.set(self.outs[0], Value::None);
            return;
        };
        if a.len() % 3 != 0 {
            if !self.showing_error {
                e.set_num(self.len, 0.0);
                self.showing_error = true;
            }
            return;
        }
        self.showing_error = false;
        for k in 0..3 {
            let v: Vec<f64> = a.iter().skip(k).step_by(3).copied().collect();
            e.set(self.outs[k], Value::Arr(Rc::new(v)));
        }
        e.set_num(self.len, (a.len() / 3) as f64);
    }
}
