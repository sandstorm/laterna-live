use crate::engine::{Builder, Dir, Engine, Kind, Op, PortId};
use crate::ops::multiport::{Multi, multi_op, truthy};
use super::bool_num::bool_num;

/// Ops.Boolean.And_v2
pub fn and_v2(b: &mut Builder) -> Box<dyn Op> {
    let m = Multi::new(b, "Booleans", Dir::In, Kind::Value, 2);
    let out = b.out_number("Result");
    multi_op(m, vec![], vec![out], |o, e| {
        let all = o.multi.ports().iter().all(|p| truthy(e.get(*p)));
        e.set_num(o.outs[0], all as i32 as f64);
    })
}

// Ops.Boolean.And / Or: no exec in the constructor
pub(super) struct BoolOp {
    pub(super) ins: Vec<PortId>,
    pub(super) out: PortId,
    pub(super) and: bool,
}

impl Op for BoolOp {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = if self.and { self.ins.iter().all(|&p| e.bool(p)) } else { self.ins.iter().any(|&p| e.bool(p)) };
        e.set_num(self.out, bool_num(v));
    }
}

pub fn bool_and(b: &mut Builder) -> Box<dyn Op> {
    let ins = (1..=2).map(|i| b.in_bool(&format!("bool {i}"), false)).collect();
    Box::new(BoolOp { ins, out: b.out_number("result"), and: true })
}
