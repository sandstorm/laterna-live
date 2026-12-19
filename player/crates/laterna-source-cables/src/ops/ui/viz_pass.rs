//! `VizPass`: visualizers that pass their input through (the drawing is editor-only).

use crate::engine::{Engine, Op, PortId};

pub(super) struct VizPass {
    pub(super) input: PortId,
    pub(super) out: PortId,
    /// outBoolNum: booleans as 0/1
    pub(super) bool_num: bool,
}

impl Op for VizPass {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.input {
            return;
        }
        let v = e.get(self.input).clone();
        let v = if self.bool_num { crate::engine::Value::Num(if v.truthy() { 1.0 } else { 0.0 }) } else { v };
        e.set(self.out, v);
    }
}
