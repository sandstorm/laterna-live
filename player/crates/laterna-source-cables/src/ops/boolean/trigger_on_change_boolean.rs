//! Ops.Boolean.TriggerOnChangeBoolean

use crate::engine::{Builder, Engine, Op, PortId};
use super::bool_in::BoolIn;

struct TriggerOnChangeBoolean {
    val: BoolIn,
    out_true: PortId,
    out_false: PortId,
}

pub fn trigger_on_change_boolean(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TriggerOnChangeBoolean { val: BoolIn::new(b, "Value", false), out_true: b.out_trigger("True"), out_false: b.out_trigger("False") })
}

impl Op for TriggerOnChangeBoolean {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        if !self.val.changed(e) {
            return;
        }
        if e.bool(self.val.port) {
            e.trigger(self.out_true);
        } else {
            e.trigger(self.out_false);
        }
    }
}
