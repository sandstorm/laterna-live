//! Timeline ops: read and control the patch timer (patch.timer) that drives animated ports.

use crate::engine::{Builder, Engine, Op, PortId};

// Ops.TimeLine.TimeLineTime --------------------------------------------------------------------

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

// Ops.TimeLine.TimeLinePlayer ------------------------------------------------------------------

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
            e.timer.set_time(t);
            e.set_num(self.out_set_time, t);
            e.trigger(self.out_play);
        } else if p == self.pause {
            e.timer.pause();
            e.trigger(self.out_pause);
        } else if p == self.rewind {
            e.timer.set_time(0.0);
            e.trigger(self.out_rewind);
        }
    }
    fn anim_frame(&mut self, e: &mut Engine, t: f64) {
        e.set_num(self.frame, (t * 30.0).round());
        e.set_num(self.time, t);
        e.set_num(self.playing, if e.timer.is_playing() { 1.0 } else { 0.0 });
    }
}

// Ops.TimeLine.TimeLinePlay --------------------------------------------------------------------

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
        } else if e.timer.is_playing() {
            e.timer.pause();
        } else {
            e.timer.play();
        }
        e.trigger(self.next);
    }
}

// Ops.TimeLine.TimeLineSetTime -----------------------------------------------------------------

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
        e.timer.set_time(if t.is_nan() { 0.0 } else { t });
        e.trigger(self.next);
    }
}

// Ops.TimeLine.AutoPlay ------------------------------------------------------------------------

struct AutoPlay;

pub fn auto_play(b: &mut Builder) -> Box<dyn Op> {
    b.e.timer.play();
    Box::new(AutoPlay)
}

impl Op for AutoPlay {}

// Ops.TimeLine.TimeLineLoop --------------------------------------------------------------------

struct TimeLineLoop {
    duration: PortId,
    trigger: PortId,
}

pub fn time_line_loop(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Execute");
    Box::new(TimeLineLoop { duration: b.in_float("duration", 2.0), trigger: b.out_trigger("trigger") })
}

impl Op for TimeLineLoop {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        if e.timer.time() > e.num(self.duration) {
            e.timer.set_time(0.0);
        }
        e.trigger(self.trigger);
    }
}

// Ops.TimeLine.TimeLineOverwrite ---------------------------------------------------------------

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
        // Animated ports downstream were already evaluated for this frame (they read lazily in
        // cables, but only once per frame), so this only affects ops that read the timer.
        e.timer.overwrite = e.num(self.time);
        e.trigger(self.next);
        e.timer.overwrite = -1.0;
    }
}

// Ops.TimeLine.TimelineValue -------------------------------------------------------------------

struct TimelineValue {
    time: PortId,
    value: PortId,
    unit: PortId,
    result: PortId,
    arr: PortId,
    ended: PortId,
}

pub fn timeline_value(b: &mut Builder) -> Box<dyn Op> {
    Box::new(TimelineValue {
        time: b.in_float("Time", 0.0),
        value: b.in_float("Value", 0.0),
        unit: b.in_string("Unit", "Seconds"),
        result: b.out_number("Result"),
        arr: b.out_array("Anim Array"),
        ended: b.out_number("Anim Finished"),
    })
}

impl TimelineValue {
    fn update(&mut self, e: &mut Engine) {
        let mut t = e.num(self.time);
        if e.get(self.unit).as_str() == "Frames" {
            t /= 30.0;
        }
        let Some(a) = e.animated.iter_mut().find(|a| a.port == self.value) else { return };
        let v = a.anim.value_at(t);
        let ended = a.anim.keys.last().map(|k| k.time <= t).unwrap_or(true);
        e.set_num(self.ended, if ended { 1.0 } else { 0.0 });
        e.set_num(self.result, v);
    }
}

impl Op for TimelineValue {
    fn patch_loaded(&mut self, e: &mut Engine) {
        if let Some(a) = e.animated.iter().find(|a| a.port == self.value) {
            let arr: Vec<f64> = a.anim.keys.iter().flat_map(|k| [k.time, k.value]).collect();
            e.set(self.arr, crate::engine::Value::Arr(std::rc::Rc::new(arr)));
        }
    }
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.time || p == self.value {
            self.update(e);
        }
    }
}
