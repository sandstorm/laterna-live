//! Ops.TimeLine.TimeLineLength

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineLength {
    length: PortId,
}

pub fn time_line_length(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("update");
    let op = TimeLineLength { length: b.out_number("Length") };
    op.update(b.e);
    Box::new(op)
}

impl TimeLineLength {
    /// patch.updateAnimMaxTime(); outLength.set(patch.animMaxTime). The anims don't change after
    /// loading here, so EVENT_ANIM_MAXTIME_CHANGE never follows.
    fn update(&self, e: &mut Engine) {
        let t = e.anim_max_time();
        e.set_num(self.length, t);
    }
}

impl Op for TimeLineLength {
    fn values_set(&mut self, e: &mut Engine) {
        self.update(e);
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        self.update(e);
    }
}
