//! Ops.String.SwitchString

use crate::engine::{Builder, Engine, Op, PortId};

struct SwitchString {
    idx: PortId,
    result: PortId,
    values: Vec<PortId>,
}

pub fn switch_string(b: &mut Builder) -> Box<dyn Op> {
    let idx = b.in_float("Index", 0.0);
    let result = b.out_string("Result");
    let values = (0..10).map(|i| b.in_string(&format!("String {i}"), "")).collect();
    Box::new(SwitchString { idx, result, values })
}

impl Op for SwitchString {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // valuePorts[idx] only exists for integer indices 0..9
        let i = e.num(self.idx);
        if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.values.len() {
            let v = e.get(self.values[i as usize]).clone();
            e.set(self.result, v);
        }
    }
}
