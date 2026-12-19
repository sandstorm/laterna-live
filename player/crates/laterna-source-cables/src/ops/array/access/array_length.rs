//! Ops.Array.ArrayLength_v2

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::array::util::StrArray;
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

struct ArrayLengthV2 {
    arr: PortId,
    len: PortId,
}

pub fn array_length_v2(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayLengthV2 { arr: b.in_array("array"), len: b.out_number("length") })
}

impl Op for ArrayLengthV2 {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let l = match e.get(self.arr) {
            Value::Arr(a) => a.len(),
            Value::Obj(o) => o.downcast_ref::<StrArray>().map_or(0, |s| s.0.len()),
            _ => 0,
        };
        e.set(self.len, Value::Num(l as f64));
    }
}

/// Ops.Array.ArrayLength (-1 without an array)
pub fn array_length(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("array"), ON("length", 0.0)], false, |c, ev| {
        if ev == Ev::Change(0) {
            let l = match c.v(0) {
                Value::Arr(a) => a.len() as f64,
                Value::Obj(o) => o.downcast_ref::<StrArray>().map(|s| s.0.len() as f64).unwrap_or(-1.0),
                _ => -1.0,
            };
            c.set(1, l);
        }
    })
}
