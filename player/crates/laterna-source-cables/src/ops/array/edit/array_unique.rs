use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use crate::ops::js::js_number_to_string;

/// Ops.Array.ArrayUnique: first occurrences by String(value) (X) or joined pairs / triplets
pub fn array_unique(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[A("array"), S("Format", "X"), OA("arrayOut"), ON("Array Length Out", 0.0)], false, |c, ev| {
        if !matches!(ev, Ev::Change(0 | 1)) {
            return;
        }
        let Some(a) = c.arr(0) else {
            c.setv(2, Value::None);
            c.set(3, 0.0);
            return;
        };
        let stride = match c.s(1).as_str() {
            "XY" => 2,
            "XYZ" => 3,
            _ => 1,
        };
        let mut seen = std::collections::HashSet::new();
        let mut out = vec![];
        let n = a.len() / stride;
        for i in 0..n {
            let item = &a[i * stride..i * stride + stride];
            let key = item.iter().map(|v| js_number_to_string(*v)).collect::<Vec<_>>().join(",");
            if seen.insert(key) {
                out.extend_from_slice(item);
            }
        }
        let len = out.len();
        c.setv(2, Value::None);
        c.set_arr(2, out);
        c.set(3, len as f64);
    })
}
