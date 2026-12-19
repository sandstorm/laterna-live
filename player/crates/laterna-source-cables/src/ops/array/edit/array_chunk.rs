//! Ops.Array.ArrayChunk

use std::rc::Rc;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::array::util::StrArray;
use crate::ops::js::js_min_signed_zero;

struct ArrayChunk {
    arr: PortId,
    begin: PortId,
    size: PortId,
    circular: PortId,
    out: PortId,
    out_length: PortId,
}

pub fn array_chunk(b: &mut Builder) -> Box<dyn Op> {
    Box::new(ArrayChunk {
        arr: b.in_array("Input Array"),
        begin: b.in_float("Begin Index", 0.0),
        size: b.in_float("Chunk Size", 1.0),
        circular: b.in_bool("Circular", false),
        out: b.out_array("Output Array"),
        out_length: b.out_number("Array length"),
    })
}

impl Op for ArrayChunk {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // JS reuses one output array (setRef); downstream aliasing is not modelled.
        let arr = e.get(self.arr).clone();
        let mut begin = e.num(self.begin).floor();
        let size = e.num(self.size).floor();
        let circular = e.bool(self.circular);
        let len = match &arr {
            Value::Arr(a) => a.len(),
            Value::Obj(o) => match o.downcast_ref::<StrArray>() {
                Some(s) => s.0.len(),
                None => return,
            },
            _ => {
                e.set(self.out, Value::None);
                return;
            }
        } as f64;
        if begin < 0.0 {
            begin = 0.0;
        }
        if circular && begin >= len {
            begin %= len;
        }
        if !(size >= 1.0) {
            e.set(self.out, Value::None);
            return;
        }
        let end = size + begin;
        // Math.min(inArr.length, begin + end) - begin  (sic: begin + end)
        let mut new_len = js_min_signed_zero(len, begin + end) - begin;
        if new_len < 0.0 {
            new_len = 0.0;
        }
        new_len = js_min_signed_zero(new_len, size);
        if new_len.is_nan() {
            new_len = 0.0;
        }
        let (b0, n) = (begin as usize, new_len as usize);
        let out = match &arr {
            Value::Arr(a) => Value::Arr(Rc::new((b0..b0 + n).map(|i| a.get(i).copied().unwrap_or(f64::NAN)).collect())),
            Value::Obj(o) => {
                let s = o.downcast_ref::<StrArray>().unwrap();
                Value::Obj(Rc::new(StrArray((b0..b0 + n).map(|i| s.0.get(i).cloned().unwrap_or_default()).collect())))
            }
            _ => return,
        };
        e.set_num(self.out_length, new_len);
        e.set(self.out, out);
    }
}
