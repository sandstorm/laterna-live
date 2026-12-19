//! Ops.TimeLine.TimeLineSetTime

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineSetTime {
    time: PortId,
    next: PortId,
}

pub fn time_line_set_time(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Update");
    Box::new(TimeLineSetTime { time: b.in_float("Time", 0.0), next: b.out_trigger("Next") })
}

impl Op for TimeLineSetTime {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let t = e.num(self.time);
        e.timeline_set_time(if t.is_nan() { 0.0 } else { t });
        e.trigger(self.next);
    }
}
