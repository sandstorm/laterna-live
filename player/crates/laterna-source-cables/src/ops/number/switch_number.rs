//! Ops.Number.SwitchNumber

use crate::engine::{Builder, Engine, Op, PortId};

struct SwitchNumber {
    idx: PortId,
    result: PortId,
    values: Vec<PortId>,
}

pub fn switch_number(b: &mut Builder) -> Box<dyn Op> {
    let idx = b.in_float("Index", 0.0);
    let result = b.out_number("Result");
    let values = (0..16).map(|i| b.in_float(&format!("Value {i}"), 0.0)).collect();
    Box::new(SwitchNumber { idx, result, values })
}

impl Op for SwitchNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // valuePorts[i]: only integer indices name a port
        let i = e.num(self.idx);
        if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.values.len() {
            let v = e.get(self.values[i as usize]).clone();
            e.set(self.result, v);
        }
    }
}
