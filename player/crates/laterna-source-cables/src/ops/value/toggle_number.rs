//! Ops.Value.ToggleNumber / NumberSwitchBoolean (old ops): bool ? a : b, no exec in the constructor

use crate::engine::{Builder, Engine, Op, PortId};

struct SwitchNumber {
    cond: PortId,
    on_true: PortId,
    on_false: PortId,
    out: PortId,
}

impl Op for SwitchNumber {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = if e.bool(self.cond) { e.num(self.on_true) } else { e.num(self.on_false) };
        e.set_num(self.out, v);
    }
}

pub fn toggle_number(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Use Value 1", false);
    let on_false = b.in_float("Value 0", 0.0);
    let on_true = b.in_float("Value 1", 1.0);
    Box::new(SwitchNumber { cond, on_true, on_false, out: b.out_number("Out Value") })
}

pub fn number_switch_boolean(b: &mut Builder) -> Box<dyn Op> {
    let cond = b.in_bool("Boolean", false);
    let on_true = b.in_float("Value true", 1.0);
    let on_false = b.in_float("Value false", 0.0);
    Box::new(SwitchNumber { cond, on_true, on_false, out: b.out_number("Result") })
}
