//! Ops.TimeLine.TimeLinePlayer

use crate::engine::{Builder, Engine, Op, PortId};

struct TimeLinePlayer {
    play: PortId,
    pause: PortId,
    rewind: PortId,
    set_time: PortId,
    out_play: PortId,
    out_pause: PortId,
    out_rewind: PortId,
    playing: PortId,
    out_set_time: PortId,
    time: PortId,
    frame: PortId,
}

pub fn time_line_player(b: &mut Builder) -> Box<dyn Op> {
    let op = TimeLinePlayer {
        play: b.in_trigger("Play"),
        pause: b.in_trigger("Pause"),
        rewind: b.in_trigger("rewind"),
        set_time: b.in_float("Set current time", 0.0),
        out_play: b.out_trigger("play trigger"),
        out_pause: b.out_trigger("pause trigger"),
        out_rewind: b.out_trigger("rewind trigger"),
        playing: b.out_number("is Playing"),
        out_set_time: b.out_number("set time (seconds)"),
        time: b.out_number("current time"),
        frame: b.out_number("current frame"),
    };
    b.anim_frame();
    Box::new(op)
}

impl Op for TimeLinePlayer {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.play {
            e.timer.play();
            let t = e.num(self.set_time);
            e.timeline_set_time(t);
            e.set_num(self.out_set_time, t);
            e.trigger(self.out_play);
        } else if p == self.pause {
            e.timer.pause();
            e.trigger(self.out_pause);
        } else if p == self.rewind {
            e.timeline_set_time(0.0);
            e.trigger(self.out_rewind);
        }
    }
    fn anim_frame(&mut self, e: &mut Engine, t: f64) {
        e.set_num(self.frame, (t * 30.0).round());
        e.set_num(self.time, t);
        e.set_num(self.playing, if e.timer.is_playing() { 1.0 } else { 0.0 });
    }
}
