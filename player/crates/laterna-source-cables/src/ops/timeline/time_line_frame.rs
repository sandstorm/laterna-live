//! Ops.TimeLine.TimeLineFrame_v2

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineFrameV2 {
    time: PortId,
}

pub fn time_line_frame_v2(b: &mut Builder) -> Box<dyn Op> {
    let time = b.out_number("time");
    b.anim_frame();
    Box::new(TimeLineFrameV2 { time })
}

impl Op for TimeLineFrameV2 {
    fn anim_frame(&mut self, e: &mut Engine, t: f64) {
        // fps = CABLES.timelineConfig ? CABLES.timelineConfig.fps : 30; Math.round(time * fps)
        let fps = e.timeline.fps.unwrap_or(30.0);
        e.set_num(self.time, (t * fps + 0.5).floor());
    }
}
