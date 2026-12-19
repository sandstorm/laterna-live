//! Ops.Array.ArraySum (adds Value to every element)

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};

struct ArraySum {
    arr: PortId,
    value: PortId,
    out: PortId,
}

pub fn array_sum(b: &mut Builder) -> Box<dyn Op> {
    let op = ArraySum { arr: b.in_array("In"), value: b.in_float("Value", 1.0), out: b.out_array("Result") };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    Box::new(op)
}

impl Op for ArraySum {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let add = e.num(self.value);
        e.set(self.out, Value::Arr(Rc::new(arr.iter().map(|x| x + add).collect())));
    }
}
