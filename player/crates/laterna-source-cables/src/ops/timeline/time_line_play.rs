//! Ops.TimeLine.TimeLinePlay

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLinePlay {
    play: PortId,
    pause: PortId,
    next: PortId,
}

pub fn time_line_play(b: &mut Builder) -> Box<dyn Op> {
    let play = b.in_trigger("Play");
    let pause = b.in_trigger("Pause");
    b.in_trigger("Toggle");
    Box::new(TimeLinePlay { play, pause, next: b.out_trigger("Next") })
}

impl Op for TimeLinePlay {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.play {
            e.timer.play();
        } else if p == self.pause {
            e.timer.pause();
        } else {
            e.timer.toggle_play();
        }
        e.trigger(self.next);
    }
}
