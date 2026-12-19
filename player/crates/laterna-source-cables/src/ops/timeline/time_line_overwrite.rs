//! Ops.TimeLine.TimeLineOverwrite

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineOverwrite {
    time: PortId,
    next: PortId,
}

pub fn time_line_overwrite(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(TimeLineOverwrite { time: b.in_float("new time", 0.0), next: b.out_trigger("trigger") })
}

impl Op for TimeLineOverwrite {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        // Animated ports downstream that were not read yet in this frame evaluate at the
        // overwritten time (Engine::update_op_anims); port.get() caches once per frame.
        e.timer.overwrite(Some(e.num(self.time)));
        e.trigger(self.next);
        e.timer.overwrite(None);
    }
}
