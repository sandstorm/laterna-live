//! Ops.TimeLine.TimeLineRewind

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineRewind {
    next: PortId,
}

pub fn time_line_rewind(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(TimeLineRewind { next: b.out_trigger("Next") })
}

impl Op for TimeLineRewind {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.timeline_set_time(0.0);
        e.trigger(self.next);
    }
}
