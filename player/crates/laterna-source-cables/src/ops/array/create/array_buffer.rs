//! Ops.Array.ArrayBuffer

use std::rc::Rc;
use crate::engine::{Builder, Engine, MAX_ELEMENTS, Op, PortId, Value};
use crate::ops::array::util::set_array_twice;

struct ArrayBuffer {
    exec: PortId,
    val: PortId,
    next: PortId,
    out: PortId,
    out_length: PortId,
    max_length: PortId,
    reset: PortId,
    arr: Vec<f64>,
}

pub fn array_buffer(b: &mut Builder) -> Box<dyn Op> {
    let mut op = ArrayBuffer {
        exec: b.in_trigger("exec"),
        val: b.in_float("Value", 0.0),
        next: b.out_trigger("Trigger out"),
        out: b.out_array("Result"),
        out_length: b.out_number("Array length"),
        max_length: b.in_float("Max Length", 100.0),
        reset: b.in_trigger("Reset"),
        arr: Vec::new(),
    };
    op.do_reset(b.e);
    Box::new(op)
}

impl ArrayBuffer {
    fn do_reset(&mut self, e: &mut Engine) {
        let n = e.num(self.max_length).floor().abs();
        let n = if n.is_finite() { e.limit("ArrayBuffer", n, MAX_ELEMENTS) as usize } else { 0 };
        self.arr = vec![0.0; n];
        set_array_twice(e, self.out, Value::Arr(Rc::new(self.arr.clone())));
        e.set_num(self.out_length, 0.0);
    }
}

impl Op for ArrayBuffer {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.max_length {
            self.do_reset(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.do_reset(e);
        } else if p == self.exec {
            let v = e.num(self.val);
            // with length 0, arr[-1] = v adds no element
            if let Some(last) = self.arr.len().checked_sub(1) {
                self.arr.rotate_left(1);
                self.arr[last] = v;
            }
            e.set(self.out, Value::Arr(Rc::new(self.arr.clone())));
            e.set_num(self.out_length, self.arr.len() as f64);
            e.trigger(self.next);
        }
    }
}
