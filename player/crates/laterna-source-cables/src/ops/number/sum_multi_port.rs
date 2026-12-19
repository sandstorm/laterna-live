use crate::engine::{Builder, Dir, Kind, Op};
use crate::ops::multiport::{Multi, multi_op};

/// Ops.Number.SumMultiPort_v2 (the sum goes to "Num Values"; "Number" is never set)
pub fn sum_multi_port_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Numbers", Dir::In, Kind::Value, 2);
    let result = b.out_number("Number");
    let num = b.out_number("Num Values");
    multi_op(m, vec![], vec![result, num], |o, e| {
        let sum: f64 = o.multi.ports().iter().map(|p| e.num(*p)).sum();
        e.set_num(o.outs[1], sum);
    })
}
