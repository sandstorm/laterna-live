//! Ops.Devices.Mobile.Pinch

use crate::engine::{Builder, Engine, Op, PortId, Value};

struct Pinch {
    scale: PortId,
}

pub fn pinch(b: &mut Builder) -> Box<dyn Op> {
    b.in_bool("Enabled", true);
    b.in_float("Min Scale", 0.0);
    b.in_float("Max Scale", 4.0);
    b.in_trigger("Reset Scale");
    b.in_bool("Limit", true);
    let scale = b.out_number("Scale");
    b.e.ports[scale].value = Value::Num(1.0);
    b.out_object("Event Details");
    b.out_number("Delta");
    Box::new(Pinch { scale })
}

impl Op for Pinch {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // reset(): without pinch gestures the scale is the initial 1
        e.set_num(self.scale, 1.0);
    }
}
