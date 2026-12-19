use std::rc::Rc;
use crate::engine::{Builder, Dir, Kind, Op, Value};
use crate::ops::multiport::{Multi, multi_op};

/// Ops.Array.ArrayMergeMultiPort
pub fn array_merge_multi_port(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Arrays", Dir::In, Kind::Array, 2);
    let out = b.out_array("Result");
    let groups = b.out_array("Groups");
    let len = b.out_number("Array length");
    multi_op(m, vec![], vec![out, groups, len], |o, e| {
        let (mut arr, mut g) = (vec![], vec![]);
        for (i, p) in o.multi.ports().iter().enumerate() {
            if let Value::Arr(a) = e.get(*p) {
                arr.extend_from_slice(a);
                g.extend(std::iter::repeat(i as f64).take(a.len()));
            }
        }
        let n = arr.len();
        e.set(o.outs[0], Value::Arr(Rc::new(arr)));
        e.set(o.outs[1], Value::Arr(Rc::new(g)));
        e.set_num(o.outs[2], n as f64);
    })
}
