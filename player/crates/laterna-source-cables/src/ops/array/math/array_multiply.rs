//! Ops.Array.ArrayMultiply (legacy)

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::array::util::set_array_twice;

struct ArrayMultiply {
    arr: PortId,
    value: PortId,
    out: PortId,
}

pub fn array_multiply(b: &mut Builder) -> Box<dyn Op> {
    let op = ArrayMultiply { arr: b.in_array("In"), value: b.in_float("Value", 1.0), out: b.out_array("Result") };
    b.e.set(op.out, Value::Arr(Rc::new(vec![])));
    Box::new(op)
}

impl Op for ArrayMultiply {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let Value::Arr(arr) = e.get(self.arr).clone() else { return };
        let mul = e.num(self.value);
        set_array_twice(e, self.out, Value::Arr(Rc::new(arr.iter().map(|x| x * mul).collect())));
    }
}
