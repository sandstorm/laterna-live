//! Ops.Math.Clamp

use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::js::{js_max, js_min};

struct Clamp {
    val: PortId,
    min: PortId,
    max: PortId,
    ignore: PortId,
    result: PortId,
}

pub fn clamp(b: &mut Builder) -> Box<dyn Op> {
    // no exec() in the constructor: the result stays 0 until an input changes
    Box::new(Clamp {
        val: b.in_float("val", 0.5),
        min: b.in_float("min", 0.0),
        max: b.in_float("max", 1.0),
        ignore: b.in_bool("ignore outside values", false),
        result: b.out_number("result"),
    })
}

impl Op for Clamp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.ignore {
            return; // no onChange handler
        }
        let (v, lo, hi) = (e.num(self.val), e.num(self.min), e.num(self.max));
        if e.bool(self.ignore) && (v > hi || v < lo) {
            return;
        }
        e.set_num(self.result, js_min(js_max(v, lo), hi));
    }
}
