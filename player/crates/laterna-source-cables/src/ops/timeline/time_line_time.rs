//! Ops.TimeLine.TimeLineTime

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineTime {
    time: PortId,
}

pub fn time_line_time(b: &mut Builder) -> Box<dyn Op> {
    let time = b.out_number("time");
    b.anim_frame();
    Box::new(TimeLineTime { time })
}

impl Op for TimeLineTime {
    fn anim_frame(&mut self, e: &mut Engine, t: f64) {
        e.set_num(self.time, t);
    }
}
