//! Ops.Boolean.IfTrueThen_v2

use crate::engine::{Builder, Engine, Op, PortId};

struct IfTrueThenV2 {
    boolean: PortId,
    then: PortId,
    otherwise: PortId,
}

pub fn if_true_then_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(IfTrueThenV2 { boolean: b.in_bool("boolean", false), then: b.out_trigger("then"), otherwise: b.out_trigger("else") })
}

impl Op for IfTrueThenV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.bool(self.boolean) {
            e.trigger(self.then);
        } else {
            e.trigger(self.otherwise);
        }
    }
}
