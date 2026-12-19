//! Ops.TimeLine.TimeLineTogglePlay

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLineTogglePlay {
    play: PortId,
    /// the port's value as cables holds it (bools are stored as 0/1), for its change check
    last: f64,
}

pub fn time_line_toggle_play(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TimeLineTogglePlay { play: b.in_bool("Play", false), last: 0.0 })
}

impl Op for TimeLineTogglePlay {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let v = e.num(self.play);
        if v == self.last {
            return;
        }
        self.last = v;
        if e.bool(self.play) {
            e.timer.play();
        } else {
            e.timer.pause();
        }
    }
}
