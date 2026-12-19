//! Ops.TimeLine.*: read and control the patch timer (patch.timer) that drives animated ports.

use laterna_algo_keyframes::Loop;
use crate::engine::{AnimRef, Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use std::any::Any;
use std::rc::Rc;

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
        } else {
            e.timer.toggle_play();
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
        e.timeline_set_time(if t.is_nan() { 0.0 } else { t });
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
            e.timeline_set_time(0.0);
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
        // Animated ports downstream that were not read yet in this frame evaluate at the
        // overwritten time (Engine::update_op_anims); port.get() caches once per frame.
        e.timer.overwrite(Some(e.num(self.time)));
        e.trigger(self.next);
        e.timer.overwrite(None);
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
    let op = TimelineValue {
        time: b.in_float("Time", 0.0),
        value: b.in_float("Value", 0.0),
        unit: b.in_string("Unit", "Seconds"),
        result: b.out_number("Result"),
        arr: b.out_array("Anim Array"),
        ended: b.out_number("Anim Finished"),
    };
    b.animated(op.value); // animVal.setAnimated(true)
    Box::new(op)
}

impl TimelineValue {
    fn update(&mut self, e: &mut Engine) {
        let mut t = e.num(self.time);
        if e.get(self.unit).as_str() == "Frames" {
            t /= 30.0;
        }
        let Some(i) = e.anim_slot(self.value) else { return };
        let v = e.anim_value(i, t);
        let ended = e.animated[i].anim.has_ended(t);
        e.set_num(self.ended, if ended { 1.0 } else { 0.0 });
        e.set_num(self.result, v);
    }
}

impl Op for TimelineValue {
    fn patch_loaded(&mut self, e: &mut Engine) {
        if let Some(a) = e.animated.iter().find(|a| a.port == self.value) {
            let arr: Vec<f64> = a.anim.keys().iter().flat_map(|k| [k.time, k.value]).collect();
            e.set(self.arr, Value::Arr(Rc::new(arr)));
        }
    }
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.time || p == self.value {
            self.update(e);
        }
    }
}

// Ops.TimeLine.TimeLineFrame_v2 ----------------------------------------------------------------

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

// Ops.TimeLine.TimeLineLength ------------------------------------------------------------------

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

// Ops.TimeLine.TimeLineRewind ------------------------------------------------------------------

struct TimeLineRewind {
    next: PortId,
}

pub fn time_line_rewind(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("exe");
    Box::new(TimeLineRewind { next: b.out_trigger("Next") })
}

impl Op for TimeLineRewind {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        e.timeline_set_time(0.0);
        e.trigger(self.next);
    }
}

// Ops.TimeLine.TimeLineTogglePlay --------------------------------------------------------------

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

// Ops.TimeLine.TimelineConfig ------------------------------------------------------------------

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

// Ops.TimeLine.GotoFrame -----------------------------------------------------------------------

struct GotoFrame {
    frame: PortId,
}

pub fn goto_frame(b: &mut Builder) -> Box<dyn Op> {
    Box::new(GotoFrame { frame: b.in_float("Frame", 0.0) })
}

impl Op for GotoFrame {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        let f = e.num(self.frame);
        e.timeline_set_time(f / 30.0);
    }
}

// Ops.TimeLine.Anim ----------------------------------------------------------------------------

const LOOP_NAMES: [&str; 4] = ["Off", "Repeat", "Mirror", "Offset"];

/// An animated "Value" port whose Anim is the op's output; with "Clip" on it is also stored in
/// the patch variable "_clip<name>", which EASING_CLIP keys play (Engine::anim_value).
struct AnimOp {
    value: PortId,
    looping: PortId,
    clip: PortId,
    clip_name: PortId,
    out_anim: PortId,
    out_length_loop: PortId,
    out_length: PortId,
    anim: Rc<dyn Any>,
    loop_changed: bool,
    /// setTimeout(update, 500) after a clip name change
    due: Option<f64>,
}

pub fn anim(b: &mut Builder) -> Box<dyn Op> {
    let value = b.in_float("Value", 0.0);
    let looping = b.in_string("loop", LOOP_NAMES[0]);
    let clip = b.in_bool("Clip", false);
    let clip_name = b.in_string("Clip Name", "");
    let out_anim = b.out_object("Anim");
    let out_length_loop = b.out_number("Loop Length");
    let out_length = b.out_number("Length");
    b.animated(value);
    let anim: Rc<dyn Any> = Rc::new(AnimRef(value));
    let mut op = AnimOp { value, looping, clip, clip_name, out_anim, out_length_loop, out_length, anim, loop_changed: false, due: None };
    op.update(b.e); // updateUi()
    b.before_frame();
    Box::new(op)
}

impl AnimOp {
    fn update(&mut self, e: &mut Engine) {
        e.set(self.out_anim, Value::Obj(self.anim.clone()));
        if e.bool(self.clip) {
            let name = format!("_clip{}", e.get(self.clip_name).as_str());
            e.set_var_value(&name, Value::Obj(self.anim.clone()));
        }
        let (len_loop, len) = match e.anim_slot(self.value).map(|i| &e.animated[i].anim) {
            Some(a) if !a.keys().is_empty() => (a.length_loop(), a.length()),
            _ => (0.0, 0.0),
        };
        e.set_num(self.out_length_loop, len_loop);
        e.set_num(self.out_length, len);
    }

    /// animVal.anim.setLoop(loopstr.indexOf(inloop.get())); -1 (unknown name) loops like Repeat
    fn apply_loop(&self, e: &mut Engine) {
        let mode = e.get(self.looping).as_str();
        let l = LOOP_NAMES.iter().position(|n| *n == mode).map_or(Loop::Repeat, |i| Loop::from_cables(i as u32));
        if let Some(i) = e.anim_slot(self.value) {
            e.animated[i].anim = e.animated[i].anim.with_looping(l);
        }
    }
}

impl Op for AnimOp {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.value || p == self.clip {
            self.update(e);
        } else if p == self.clip_name {
            self.due = Some(e.now + 0.5);
        } else if p == self.looping {
            self.loop_changed = true;
            self.apply_loop(e);
        }
    }
    /// the patch file's anim (loaded after all port values here) comes before the loop port in
    /// cables, so a changed loop port wins
    fn values_set(&mut self, e: &mut Engine) {
        if self.loop_changed {
            self.apply_loop(e);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, now: f64) {
        if self.due.is_some_and(|d| d <= now) {
            self.due = None;
            self.update(e);
        }
    }
}

// Ops.TimeLine.AnimGetValue --------------------------------------------------------------------

struct AnimGetValue {
    anim: PortId,
    time: PortId,
    value: PortId,
    loop_index: PortId,
}

pub fn anim_get_value(b: &mut Builder) -> Box<dyn Op> {
    Box::new(AnimGetValue { anim: b.in_object("Anim"), time: b.in_float("Time", 0.0), value: b.out_number("Value"), loop_index: b.out_number("Loop") })
}

impl Op for AnimGetValue {
    fn changed(&mut self, e: &mut Engine, _p: PortId) {
        // inAnim.get() || new CABLES.Anim(): an empty anim plays 0
        let t = e.num(self.time);
        let slot = match e.get(self.anim) {
            Value::Obj(o) => o.downcast_ref::<AnimRef>().map(|r| r.0),
            _ => None,
        }
        .and_then(|p| e.anim_slot(p));
        let (v, l) = match slot {
            Some(i) => (e.anim_value(i, t), e.animated[i].anim.loop_index(t)),
            None => (0.0, 0.0),
        };
        e.set_num(self.value, v);
        e.set_num(self.loop_index, l);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.TimeLine.Anim", anim);
    r.insert("Ops.TimeLine.AnimGetValue", anim_get_value);
    r.insert("Ops.TimeLine.AutoPlay", auto_play);
    r.insert("Ops.TimeLine.GotoFrame", goto_frame);
    r.insert("Ops.TimeLine.TimelineConfig", timeline_config);
    r.insert("Ops.TimeLine.TimeLineFrame_v2", time_line_frame_v2);
    r.insert("Ops.TimeLine.TimeLineLength", time_line_length);
    r.insert("Ops.TimeLine.TimeLineLoop", time_line_loop);
    r.insert("Ops.TimeLine.TimeLineOverwrite", time_line_overwrite);
    r.insert("Ops.TimeLine.TimeLinePlay", time_line_play);
    r.insert("Ops.TimeLine.TimeLinePlayer", time_line_player);
    r.insert("Ops.TimeLine.TimeLineRewind", time_line_rewind);
    r.insert("Ops.TimeLine.TimeLineSetTime", time_line_set_time);
    r.insert("Ops.TimeLine.TimeLineTime", time_line_time);
    r.insert("Ops.TimeLine.TimeLineTogglePlay", time_line_toggle_play);
    r.insert("Ops.TimeLine.TimelineValue", timeline_value);
}
