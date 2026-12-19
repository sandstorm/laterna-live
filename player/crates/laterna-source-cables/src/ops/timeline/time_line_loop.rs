//! Ops.TimeLine.TimeLineLoop

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineLoop {
    duration: PortId,
    trigger: PortId,
}

pub fn time_line_loop(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(TimeLineLoop { duration: b.in_float("duration", 2.0), trigger: b.out_trigger("trigger") })
}

impl Op for TimeLineLoop {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.timer.time() > e.num(self.duration) {
            e.timeline_set_time(0.0);
        }
        e.trigger(self.trigger);
    }
}
