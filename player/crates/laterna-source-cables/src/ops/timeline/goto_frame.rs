//! Ops.TimeLine.GotoFrame

use crate::engine::{Builder, Engine, Op, PortId};

struct GotoFrame {
    frame: PortId,
}

pub fn goto_frame(b: &mut Builder) -> Box<dyn Op> {
    Box::new(GotoFrame { frame: b.in_float("Frame", 0.0) })
}

impl Op for GotoFrame {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let f = e.num(self.frame);
        e.timeline_set_time(f / 30.0);
    }
}
