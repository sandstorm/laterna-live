use std::rc::Rc;
use crate::engine::{Builder, Dir, Kind, Op, Value};
use crate::ops::js::parse_float;
use crate::ops::multiport::{Multi, multi_op};

/// Ops.Array.NumbersToArrayMultiPort_v2
pub fn numbers_to_array_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Numbers", Dir::In, Kind::Value, 2);
    let out = b.out_array("Result");
    let num = b.out_number("Num Values");
    multi_op(m, vec![], vec![out, num], |o, e| {
        // parseFloat(v) || 0
        let arr: Vec<f64> = o
            .multi
            .ports()
            .iter()
            .map(|p| {
                let v = match e.get(*p) {
                    Value::Str(s) => parse_float(s),
                    v => v.num(),
                };
                if v.is_nan() { 0.0 } else { v }
            })
            .collect();
        let n = arr.len();
        e.set(o.outs[0], Value::Arr(Rc::new(arr)));
        e.set_num(o.outs[1], n as f64);
    })
}
