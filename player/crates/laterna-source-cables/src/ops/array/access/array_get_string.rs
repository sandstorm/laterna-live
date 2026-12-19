//! Ops.Array.ArrayGetString

use crate::engine::{Builder, Engine, Op, PortId, Value};
use super::arr3_index::arr3_index;

struct ArrayGetString {
    array: PortId,
    index: PortId,
    result: PortId,
}

pub fn array_get_string(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayGetString { array: b.in_array("array"), index: b.in_float("index", 0.0), result: b.out_string("result") })
}

impl Op for ArrayGetString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let arr = e.get(self.array).clone();
        if matches!(arr, Value::None) {
            return;
        }
        // result.set(arr[index]): the raw element (a number stays a number), undefined -> None
        let v = arr3_index(&arr, e.num(self.index)).unwrap_or(Value::None);
        e.set(self.result, v);
    }
}
