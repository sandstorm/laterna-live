//! Ops.Anim.Timer_v2

use crate::engine::{Builder, Engine, Op, PortId};

struct TimerV2 {
    speed: PortId,
    play: PortId,
    reset: PortId,
    out: PortId,
    start: f64,
    last: Option<f64>,
    time: f64,
}

pub fn timer_v2(b: &mut Builder) -> Box<dyn Op> {
    let op = TimerV2 {
        speed: b.in_float("Speed", 1.0),
        play: b.in_bool("Play", true),
        reset: b.in_trigger("Reset"),
        out: {
            b.in_bool("Sync to timeline", false);
            b.out_number("Time")
        },
        start: b.e.now, // CABLES.Timer.play() in the constructor
        last: None,
        time: 0.0,
    };
    b.anim_frame();
    Box::new(op)
}

impl Op for TimerV2 {
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.time = 0.0;
            self.last = None;
            self.start = e.now;
            e.set_num(self.out, 0.0);
        }
    }
    fn anim_frame(&mut self, e: &mut Engine, _t: f64) {
        if !e.bool(self.play) {
            return;
        }
        let timer_val = e.now - self.start;
        let Some(last) = self.last else {
            self.last = Some(timer_val);
            return;
        };
        self.time += (timer_val - last).abs() * e.num(self.speed);
        self.last = Some(timer_val);
        if self.time.is_nan() {
            self.time = 0.0;
        }
        e.set_num(self.out, self.time);
    }
}
