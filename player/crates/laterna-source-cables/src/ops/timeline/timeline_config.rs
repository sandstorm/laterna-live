//! Ops.TimeLine.TimelineConfig

use crate::engine::{Builder, Engine, Op, PortId};

struct TimelineConfig {
    fps: PortId,
    fade: PortId,
}

pub fn timeline_config(b: &mut Builder) -> Box<dyn Op> {
    let fps = b.in_float("FPS", 30.0);
    b.in_bool("Restrict to frames", true);
    let fade = b.in_bool("Fade in Frames", true);
    b.out_number("Duration Seconds"); // never set
    Box::new(TimelineConfig { fps, fade })
}

impl Op for TimelineConfig {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        // CABLES.timelineConfig.fps (fadeInFrames/restrictToFrames are only read by the editor)
        if p == self.fps || p == self.fade {
            e.timeline.fps = Some(e.num(self.fps));
        }
    }
}
