use crate::engine::{Builder, Engine, Op, PortId};

/// Ops.Ui.VizNumber: outNum.set(inNum.get()) on change (the constructor's update() sets 0 = default)
pub(super) struct VizNumber {
    pub(super) input: PortId,
    pub(super) out: PortId,
}

pub fn ui_viz_number(b: &mut Builder) -> Box<dyn Op> {
    Box::new(VizNumber { input: b.in_float("Number", 0.0), out: b.out_number("Result") })
}

impl Op for VizNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.get(self.input).clone();
        e.set(self.out, v);
    }
}
