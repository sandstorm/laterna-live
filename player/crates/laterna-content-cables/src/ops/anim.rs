//! Ops.Anim.*: value animators driven by triggers or the frame loop.
//!
//! Time sources, as in the JavaScript ops:
//!  - `CABLES.now()` / `performance.now()` are the patch clock, `e.now` (seconds here, ms in JS)
//!  - `patch.freeTimer` started with the patch and is updated at the start of every frame
//!  - `onAnimFrame(time)` receives the timeline time
//! Bool inputs are number ports here: `op.inBool` stores 1/0, and Port.set compares with `!==`.

use laterna_algo_keyframes::{Anim, easing, Key};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;

/// `new CABLES.Anim()`
pub(crate) fn new_anim(_b: &mut Builder) -> Anim {
    Anim::default()
}

/// Anim.easingFromString; unknown names (e.g. "Clip") leave the key linear.
pub(crate) fn easing_from_string(s: &str) -> u32 {
    use easing::*;
    match s {
        "absolute" => ABSOLUTE,
        "smoothstep" => SMOOTHSTEP,
        "smootherstep" => SMOOTHERSTEP,
        "Cubic In" => CUBIC_IN,
        "Cubic Out" => CUBIC_OUT,
        "Cubic In Out" => CUBIC_INOUT,
        "Expo In" => EXPO_IN,
        "Expo Out" => EXPO_OUT,
        "Expo In Out" => EXPO_INOUT,
        "Sin In" => SIN_IN,
        "Sin Out" => SIN_OUT,
        "Sin In Out" => SIN_INOUT,
        "Back In" => BACK_IN,
        "Back Out" => BACK_OUT,
        "Back In Out" => BACK_INOUT,
        "Elastic In" => ELASTIC_IN,
        "Elastic Out" => ELASTIC_OUT,
        "Bounce In" => BOUNCE_IN,
        "Bounce Out" => BOUNCE_OUT,
        "Quart In" => QUART_IN,
        "Quart Out" => QUART_OUT,
        "Quart In Out" => QUART_INOUT,
        "Quint In" => QUINT_IN,
        "Quint Out" => QUINT_OUT,
        "Quint In Out" => QUINT_INOUT,
        _ => LINEAR,
    }
}

/// Anim.setValue(time, value) with the anim's defaultEasing for new keys.
/// Returns the index of the key that was set.
pub(crate) fn set_key(a: &mut Anim, time: f64, value: f64, ease: u32) -> usize {
    if let Some(i) = a.keys.iter().position(|k| k.time == time) {
        a.keys[i].value = value;
        return i;
    }
    a.keys.push(Key::new(time, value, ease));
    if a.keys.windows(2).any(|w| w[0].time > w[1].time) {
        a.keys.sort_by(|x, y| x.time.partial_cmp(&y.time).unwrap_or(std::cmp::Ordering::Equal));
    }
    a.keys.iter().position(|k| k.time == time).unwrap_or(0)
}

/// Anim.hasEnded(time)
fn has_ended(a: &Anim, time: f64) -> bool {
    a.keys.last().map(|k| k.time <= time).unwrap_or(true)
}

/// Port created by Anim.createPort(op, "easing"): a dropdown of easing names, "linear" by default.
fn easing_port(b: &mut Builder) -> PortId {
    b.in_string("easing", "linear")
}

// Ops.Anim.SineAnim ------------------------------------------------------------------------------

struct SineAnim {
    exe: PortId,
    mode: PortId,
    phase: PortId,
    freq: PortId,
    amp: PortId,
    out: PortId,
    result: PortId,
    cosine: bool,
    /// patch.freeTimer start (it plays from the patch constructor on)
    free_start: f64,
}

pub fn sine_anim(b: &mut Builder) -> Box<dyn Op> {
    let mut op = SineAnim {
        exe: b.in_trigger("exe"),
        mode: b.in_string("Mode", "Sine"),
        phase: b.in_float("phase", 0.0),
        freq: b.in_float("frequency", 1.0),
        amp: b.in_float("amplitude", 1.0),
        out: b.out_trigger("Trigger out"),
        result: b.out_number("result"),
        cosine: false,
        free_start: b.e.now,
    };
    op.exec(b.e);
    op.mode_changed(b.e);
    Box::new(op)
}

impl SineAnim {
    fn mode_changed(&mut self, e: &mut Engine) {
        match e.get(self.mode).as_str().as_str() {
            "Sine" => self.cosine = false,
            "Cosine" => self.cosine = true,
            _ => {}
        }
        self.exec(e);
    }
    fn exec(&mut self, e: &mut Engine) {
        // freeTimer.get(): 0 until the first frame updated it
        let t = if e.frame == 0 { 0.0 } else { e.now - self.free_start };
        let x = t * e.num(self.freq) + e.num(self.phase);
        let v = e.num(self.amp) * if self.cosine { x.cos() } else { x.sin() };
        e.set_num(self.result, v);
        e.trigger(self.out);
    }
}

impl Op for SineAnim {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.mode {
            self.mode_changed(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exe {
            self.exec(e);
        }
    }
}

// Ops.Anim.LFO_v4 --------------------------------------------------------------------------------

const MODE_TIME_INPUT: &str = "Time Input";

const MODE_TIMELINE: &str = "Timeline";

struct LfoV4 {
    freq: PortId,
    wave: PortId,
    pulse_width: PortId,
    seed: PortId,
    phase: PortId,
    mode: PortId,
    time: PortId,
    play: PortId,
    reset: PortId,
    range_min: PortId,
    range_max: PortId,
    result: PortId,
    cycle_pos: PortId,
    cycle_out: PortId,
    /// the op's own CABLES.Timer (updated from performance.now(), not the frame timestamp)
    timer: laterna_algo_keyframes::Timer,
    last_timer_time: Option<f64>,
    pos: f64,
    last_cycle: f64,
}

pub fn lfo_v4(b: &mut Builder) -> Box<dyn Op> {
    let mut op = LfoV4 {
        freq: b.in_float("Frequency", 1.0),
        wave: b.in_string("Waveform", "sine"),
        pulse_width: b.in_float("Pulse Width", 0.5),
        seed: b.in_float("Seed", 0.0),
        phase: b.in_float("Phase", 0.0),
        mode: b.in_string("Timer", "Auto"),
        time: b.in_float("Time", 0.0),
        play: b.in_float("Play", 1.0),
        reset: b.in_trigger("Reset"),
        range_min: b.in_float("Range Min", -1.0),
        range_max: b.in_float("Range Max", 1.0),
        result: b.out_number("Result"),
        cycle_pos: b.out_number("Cycle Position"),
        cycle_out: b.out_trigger("Cycle"),
        timer: Default::default(),
        last_timer_time: None,
        pos: 0.0,
        last_cycle: 0.0,
    };
    b.anim_frame();
    op.timer.update(b.e.now);
    op.update_play(b.e);
    op.update_ui(b.e);
    Box::new(op)
}

/// CABLES.map(x, -1, 1, min, max) (clamped, no easing)
fn map_range(x: f64, new_min: f64, new_max: f64) -> f64 {
    let (old_min, old_max) = (-1.0, 1.0);
    if x >= old_max {
        return new_max;
    }
    if x <= old_min {
        return new_min;
    }
    let (lo, hi) = (new_min.min(new_max), new_min.max(new_max));
    let portion = (x - old_min) * (hi - lo) / (old_max - old_min);
    if lo != new_min { hi - portion } else { portion + lo }
}

impl LfoV4 {
    fn mode(&self, e: &Engine) -> String {
        e.get(self.mode).as_str()
    }
    fn update_ui(&mut self, e: &mut Engine) {
        if self.mode(e) == MODE_TIME_INPUT {
            self.set_pos(e, e.num(self.time) * e.num(self.freq));
        } else {
            self.update(e);
        }
    }
    fn update_play(&mut self, e: &mut Engine) {
        if e.bool(self.play) {
            self.timer.play_at(e.now);
        } else {
            self.timer.pause();
        }
    }
    fn set_pos(&mut self, e: &mut Engine, p: f64) {
        self.pos = if p.is_nan() { 0.0 } else { p };
        self.update(e);
    }
    fn random(&self, e: &Engine, cycle: f64) -> f64 {
        let x = (cycle * 12.9898 + e.num(self.seed) * 78.233).sin() * 43758.5453;
        (x - x.floor()) * 2.0 - 1.0
    }
    fn wave(&self, e: &Engine, p: f64, cycle: f64) -> f64 {
        match e.get(self.wave).as_str().as_str() {
            "random" => self.random(e, cycle),
            "smooth random" => {
                let smooth = p * p * (3.0 - 2.0 * p);
                let from = self.random(e, cycle);
                from + (self.random(e, cycle + 1.0) - from) * smooth
            }
            "triangle" => {
                if p < 0.5 { p * 4.0 - 1.0 } else { 3.0 - p * 4.0 }
            }
            "ramp up" => p * 2.0 - 1.0,
            "ramp down" => 1.0 - p * 2.0,
            "square" => {
                if p < 1.0 - e.num(self.pulse_width) { -1.0 } else { 1.0 }
            }
            _ => -(p * std::f64::consts::TAU).cos(),
        }
    }
    fn update(&mut self, e: &mut Engine) {
        let shifted = self.pos + e.num(self.phase);
        let cycle = shifted.floor();
        let p = shifted - cycle;
        let v = map_range(self.wave(e, p, cycle), e.num(self.range_min), e.num(self.range_max));
        e.set_num(self.result, v);
        e.set_num(self.cycle_pos, p);
        // `cycle != lastCycle` is true for NaN too
        if cycle != self.last_cycle || cycle.is_nan() {
            self.last_cycle = cycle;
            e.trigger(self.cycle_out);
        }
    }
}

impl Op for LfoV4 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.wave || p == self.mode {
            self.update_ui(e);
        } else if p == self.play {
            self.update_play(e);
        } else if p == self.time || p == self.freq {
            if self.mode(e) == MODE_TIME_INPUT {
                self.set_pos(e, e.num(self.time) * e.num(self.freq));
            } else {
                self.update(e);
            }
        } else if p == self.pulse_width || p == self.seed || p == self.phase || p == self.range_min || p == self.range_max {
            self.update(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.last_timer_time = None;
            self.timer.update(e.now);
            self.timer.set_time(0.0);
            self.last_cycle = 0.0;
            self.set_pos(e, 0.0);
        }
    }
    fn anim_frame(&mut self, e: &mut Engine, time: f64) {
        let mode = self.mode(e);
        if mode == MODE_TIME_INPUT {
            return;
        }
        // CABLES.overwriteTime is only set by the editor/exporter
        if mode == MODE_TIMELINE {
            self.set_pos(e, time * e.num(self.freq));
            return;
        }
        self.timer.update(e.now);
        let timer_time = self.timer.time();
        let last = *self.last_timer_time.get_or_insert(timer_time);
        let delta = (timer_time - last).abs();
        self.last_timer_time = Some(timer_time);
        if !self.timer.is_playing() {
            return;
        }
        self.set_pos(e, self.pos + delta * e.num(self.freq));
    }
}

// Ops.Anim.Smooth --------------------------------------------------------------------------------

struct Smooth {
    exec: PortId,
    mode: PortId,
    value: PortId,
    next: PortId,
    div_up_port: PortId,
    div_down_port: PortId,
    result: PortId,
    val: f64,
    goal: f64,
    old_val: f64,
    /// performance.now() of the last update, ms (0 = never)
    last_trigger: f64,
    div_up: f64,
    div_down: f64,
    finished: bool,
    up_down: bool,
}

pub fn smooth(b: &mut Builder) -> Box<dyn Op> {
    let exec = b.in_trigger("Update");
    let mode = b.in_float("Separate inc/dec", 0.0);
    let value = b.in_float("Value", 0.0);
    let next = b.out_trigger("Next");
    let div_up_port = b.in_float("Inc factor", 4.0);
    let div_down_port = b.in_float("Dec factor", 4.0);
    let result = b.out_number("Result");
    let mut op = Smooth { exec, mode, value, next, div_up_port, div_down_port, result, val: 0.0, goal: 0.0, old_val: 0.0, last_trigger: 0.0, div_up: 0.0, div_down: 0.0, finished: true, up_down: false };
    op.filter_changed(b.e);
    op.get_divisors(b.e);
    b.hide(mode);
    op.update(b.e);
    Box::new(op)
}

impl Smooth {
    fn filter_changed(&mut self, e: &mut Engine) {
        self.up_down = e.bool(self.mode);
        self.get_divisors(e);
        self.update(e);
    }
    fn get_divisors(&mut self, e: &Engine) {
        self.div_up = e.num(self.div_up_port);
        self.div_down = if self.up_down { e.num(self.div_down_port) } else { e.num(self.div_up_port) };
        // NaN fails `<=`, so it is tested separately, as in the JS
        if self.div_up <= 0.2 || self.div_up.is_nan() {
            self.div_up = 0.2;
        }
        if self.div_down <= 0.2 || self.div_down.is_nan() {
            self.div_down = 0.2;
        }
    }
    fn update(&mut self, e: &mut Engine) {
        let now = e.now * 1000.0;
        // tm = (now - last) / (now - last): 1, unless the two readings differ by the
        // clock's sub-microsecond step
        let tm = 1.0;
        if now - self.last_trigger > 500.0 || self.last_trigger == 0.0 {
            let v = e.num(self.value);
            self.val = if v != 0.0 && !v.is_nan() { v } else { 0.0 };
        }
        self.last_trigger = now;
        if self.val.is_nan() {
            self.val = 0.0;
        }
        let diff = self.goal - self.val;
        if diff >= 0.0 {
            self.val += diff / (self.div_down * tm);
        } else {
            self.val += diff / (self.div_up * tm);
        }
        if diff.abs() < 0.00001 {
            self.val = self.goal;
        }
        if self.val.is_nan() || self.val.is_infinite() {
            self.val = e.num(self.value);
        }
        if self.old_val != self.val {
            e.set_num(self.result, self.val);
            self.old_val = self.val;
        }
        if self.val == self.goal && !self.finished {
            self.finished = true;
            e.set_num(self.result, self.val);
        }
    }
}

impl Op for Smooth {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.value {
            self.finished = false;
            self.goal = e.num(self.value);
        } else if p == self.div_up_port || p == self.div_down_port {
            self.get_divisors(e);
        } else if p == self.mode {
            self.filter_changed(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.exec {
            self.update(e);
            e.trigger(self.next);
        }
    }
}

// Ops.Anim.RandomAnim_v2 -------------------------------------------------------------------------

struct RandomAnimV2 {
    exe: PortId,
    min: PortId,
    max: PortId,
    duration: PortId,
    pause: PortId,
    next: PortId,
    result: PortId,
    looped: PortId,
    easing: PortId,
    anim: Anim,
    ease: u32,
    needs_reinit: bool,
    /// --- math2 --- old Ops.Anim.RandomAnim: seeded ("random seed" + counter * 100), no pause key when 0
    seed: Option<PortId>,
    counter: f64,
}

pub fn random_anim(b: &mut Builder) -> Box<dyn Op> {
    random_anim_impl(b, true)
}

pub fn random_anim_v2(b: &mut Builder) -> Box<dyn Op> {
    random_anim_impl(b, false)
}

fn random_anim_impl(b: &mut Builder, v1: bool) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let min = b.in_float("min", 0.0);
    let max = b.in_float("max", 1.0);
    let seed = if v1 { Some(b.in_float("random seed", 0.0)) } else { None };
    let duration = b.in_float("duration", 0.5);
    let pause = b.in_float("pause between", 0.0);
    let next = b.out_trigger("Next");
    let result = b.out_number("result");
    let looped = b.out_trigger("Looped");
    let anim = new_anim(b);
    let easing = easing_port(b);
    Box::new(RandomAnimV2 { exe, min, max, duration, pause, next, result, looped, easing, anim, ease: easing::LINEAR, needs_reinit: true, seed, counter: 0.0 })
}

impl RandomAnimV2 {
    fn get_random(&self, e: &mut Engine) -> f64 {
        let min = e.num(self.min);
        let r = if self.seed.is_some() { e.seeded_random() } else { e.random.next() };
        r * (e.num(self.max) - min) + min
    }
    fn reinit(&mut self, e: &mut Engine) {
        if let Some(seed) = self.seed {
            e.random_seed = e.num(seed) + self.counter * 100.0;
        }
        let v = self.get_random(e);
        self.init(e, v);
        self.needs_reinit = false;
    }
    fn init(&mut self, e: &mut Engine, v: f64) {
        self.anim.keys.clear();
        let now = e.now;
        let pause = e.num(self.pause);
        set_key(&mut self.anim, now, v, self.ease);
        if self.seed.is_none() || pause != 0.0 {
            set_key(&mut self.anim, now + pause, v, self.ease);
        }
        let r = self.get_random(e);
        set_key(&mut self.anim, e.num(self.duration) + now + pause, r, self.ease);
    }
}

impl Op for RandomAnimV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = easing_from_string(&e.get(self.easing).as_str());
            self.reinit(e);
        } else if p == self.min || p == self.max || p == self.pause || p == self.duration || Some(p) == self.seed {
            self.needs_reinit = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        if self.needs_reinit {
            self.reinit(e);
        }
        let t = e.now;
        let v = self.anim.value_at(t);
        if has_ended(&self.anim, t) {
            self.counter += 1.0;
            self.anim.keys.clear();
            self.init(e, v);
            e.trigger(self.looped);
        }
        e.set_num(self.result, v);
        e.trigger(self.next);
    }
}

// Ops.Anim.SimpleAnim_v2 -------------------------------------------------------------------------

struct SimpleAnimV2 {
    exe: PortId,
    reset: PortId,
    rewind: PortId,
    start: PortId,
    end: PortId,
    duration: PortId,
    looping: PortId,
    wait_for_reset: PortId,
    next: PortId,
    result: PortId,
    finished: PortId,
    finished_trigger: PortId,
    easing: PortId,
    anim: Anim,
    ease: u32,
    resetted: bool,
    /// easing the keys were last set to (-1: none yet)
    current_easing: i64,
    /// --- math2 --- old Ops.Anim.SimpleAnim: looping leaves key 2 alone, finished also fires while looping
    v1: bool,
}

pub fn simple_anim(b: &mut Builder) -> Box<dyn Op> {
    simple_anim_impl(b, true)
}

pub fn simple_anim_v2(b: &mut Builder) -> Box<dyn Op> {
    simple_anim_impl(b, false)
}

fn simple_anim_impl(b: &mut Builder, v1: bool) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let reset = b.in_trigger("reset");
    let rewind = b.in_trigger("rewind");
    let start = b.in_float("start", 0.0);
    let end = b.in_float("end", 1.0);
    let duration = b.in_float("duration", 0.5);
    let looping = b.in_float("loop", 0.0);
    let wait_for_reset = b.in_float("Wait for Reset", 1.0);
    let next = b.out_trigger("Next");
    let result = b.out_number("result");
    let finished = b.out_number("finished");
    let finished_trigger = b.out_trigger("Finished Trigger");
    let anim = new_anim(b);
    let easing = easing_port(b);
    let mut op = SimpleAnimV2 { exe, reset, rewind, start, end, duration, looping, wait_for_reset, next, result, finished, finished_trigger, easing, anim, ease: easing::LINEAR, resetted: false, current_easing: -1, v1 };
    op.init(b.e);
    Box::new(op)
}

impl SimpleAnimV2 {
    fn init(&mut self, e: &mut Engine) {
        if self.anim.keys.len() != 3 {
            for t in [0.0, 1.0, 2.0] {
                set_key(&mut self.anim, t, 0.0, self.ease);
            }
        }
        // the keys are edited in place, without re-sorting (as in the JS)
        let now = e.now;
        let set_easing = self.ease as i64 != self.current_easing;
        let k = &mut self.anim.keys;
        k[0].time = now;
        k[0].value = e.num(self.start);
        k[1].time = e.num(self.duration) + now;
        k[1].value = e.num(self.end);
        let keep2 = self.v1 && e.bool(self.looping);
        if !keep2 {
            k[2].time = k[1].time;
            k[2].value = k[1].value;
        }
        if set_easing {
            for key in k.iter_mut().take(if keep2 { 2 } else { 3 }) {
                key.easing = self.ease;
            }
        }
        self.anim.looping = e.bool(self.looping) as u32;
        e.set_num(self.finished, 0.0);
        self.current_easing = self.ease as i64;
    }
}

impl Op for SimpleAnimV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = easing_from_string(&e.get(self.easing).as_str());
            self.init(e);
        } else if p == self.looping || p == self.duration {
            self.init(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.reset {
            self.resetted = true;
            self.init(e);
        } else if p == self.rewind {
            let (now, start) = (e.now, e.num(self.start));
            for k in self.anim.keys.iter_mut() {
                k.time = now;
                k.value = start;
            }
            e.set_num(self.result, start);
        } else if p == self.exe {
            if e.bool(self.wait_for_reset) && !self.resetted {
                let s = e.num(self.start);
                e.set_num(self.result, s);
                e.trigger(self.next);
                return;
            }
            let t = e.now;
            let v = self.anim.value_at(t);
            e.set_num(self.result, v);
            if has_ended(&self.anim, t) && (self.v1 || !e.bool(self.looping)) {
                if !e.bool(self.finished) {
                    e.trigger(self.finished_trigger);
                }
                e.set_num(self.finished, 1.0);
            }
            e.trigger(self.next);
        }
    }
}

// Ops.Anim.BoolAnim ------------------------------------------------------------------------------

struct BoolAnim {
    exe: PortId,
    bool_in: PortId,
    easing: PortId,
    duration: PortId,
    dir: PortId,
    value_false: PortId,
    value_true: PortId,
    next: PortId,
    value: PortId,
    finished: PortId,
    finished_trigger: PortId,
    anim: Anim,
    ease: u32,
    /// CABLES.now() at construction, seconds
    start_time: f64,
}

pub fn bool_anim(b: &mut Builder) -> Box<dyn Op> {
    let anim = new_anim(b);
    let exe = b.in_trigger("exe");
    let bool_in = b.in_float("bool", 0.0);
    let easing = easing_port(b);
    let duration = b.in_float("duration", 0.25);
    let dir = b.in_string("Direction", "Both");
    let value_false = b.in_float("value false", 0.0);
    let value_true = b.in_float("value true", 1.0);
    let next = b.out_trigger("trigger");
    let value = b.out_number("value");
    let finished = b.out_number("finished");
    let finished_trigger = b.out_trigger("Finished Trigger");
    let start_time = b.e.now;
    let mut op = BoolAnim { exe, bool_in, easing, duration, dir, value_false, value_true, next, value, finished, finished_trigger, anim, ease: easing::LINEAR, start_time };
    op.set_anim(b.e);
    Box::new(op)
}

impl BoolAnim {
    fn set_anim(&mut self, e: &mut Engine) {
        let dir = e.get(self.dir).as_str();
        // "Animate Both" is the old name of "Both"; both behave the same below
        e.set_num(self.finished, 0.0);
        let now = e.now - self.start_time;
        let old = self.anim.value_at(now);
        self.anim.keys.clear();
        set_key(&mut self.anim, now, old, self.ease);
        let dur = e.num(self.duration);
        if !e.bool(self.bool_in) {
            let v = e.num(self.value_false);
            set_key(&mut self.anim, if dir != "Only True" { now + dur } else { now }, v, self.ease);
        } else {
            let v = e.num(self.value_true);
            set_key(&mut self.anim, if dir != "Only False" { now + dur } else { now }, v, self.ease);
        }
    }
}

impl Op for BoolAnim {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            // createPort without a callback: only the default easing for new keys changes
            self.ease = easing_from_string(&e.get(self.easing).as_str());
        } else if p == self.dir || p == self.bool_in || p == self.value_false || p == self.value_true || p == self.duration {
            self.set_anim(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let t = e.now - self.start_time;
        let v = self.anim.value_at(t);
        e.set_num(self.value, v);
        if has_ended(&self.anim, t) {
            if !e.bool(self.finished) {
                e.trigger(self.finished_trigger);
            }
            e.set_num(self.finished, 1.0);
        }
        e.trigger(self.next);
    }
}

// Ops.Anim.AnimNumber ----------------------------------------------------------------------------

struct AnimNumber {
    exe: PortId,
    value: PortId,
    duration: PortId,
    next: PortId,
    result: PortId,
    finished: PortId,
    easing: PortId,
    anim: Anim,
    ease: u32,
    /// performance.now() of the last exe, ms
    last_time: f64,
    first_time: bool,
    /// the key holding the `triggerFinished` callback: (time, already triggered)
    cb_key: Option<(f64, bool)>,
}

pub fn anim_number(b: &mut Builder) -> Box<dyn Op> {
    let exe = b.in_trigger("exe");
    let value = b.in_float("Value", 0.0);
    let duration = b.in_float("duration", 0.0);
    let next = b.out_trigger("Next");
    let result = b.out_number("result");
    let finished = b.out_trigger("Finished");
    // duration.set(0.5) before its onChange is assigned
    b.e.ports[duration].value = crate::engine::Value::Num(0.5);
    let anim = new_anim(b);
    let easing = easing_port(b);
    Box::new(AnimNumber { exe, value, duration, next, result, finished, easing, anim, ease: easing::LINEAR, last_time: 0.0, first_time: true, cb_key: None })
}

impl AnimNumber {
    /// anim.getValue(t), including the key callback (fires once when the time reaches its key)
    fn value_at(&mut self, e: &mut Engine, t: f64) -> f64 {
        if self.anim.keys.is_empty() {
            return 0.0;
        }
        if let Some((kt, done)) = self.cb_key.as_mut() {
            if !*done && t >= *kt {
                *done = true;
                e.trigger(self.finished);
            }
        }
        self.anim.value_at(t)
    }
    fn init(&mut self, e: &mut Engine) {
        let now = e.now;
        // anim.clear(now): keep the current value as the first key
        let v = self.value_at(e, now);
        self.anim.keys.clear();
        self.cb_key = None;
        set_key(&mut self.anim, now, v, self.ease);
        if self.first_time {
            set_key(&mut self.anim, now, e.num(self.value), self.ease);
        }
        let t = e.num(self.duration) + now;
        set_key(&mut self.anim, t, e.num(self.value), self.ease);
        self.cb_key = Some((t, false));
        self.first_time = false;
    }
}

impl Op for AnimNumber {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.easing {
            self.ease = easing_from_string(&e.get(self.easing).as_str());
            self.init(e);
        } else if p == self.duration || p == self.value {
            self.init(e);
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.exe {
            return;
        }
        let now_ms = e.now * 1000.0;
        if now_ms - self.last_time > 300.0 {
            self.first_time = true;
            self.init(e);
        }
        self.last_time = now_ms;
        let v = self.value_at(e, e.now);
        e.set_num(self.result, v);
        e.trigger(self.next);
    }
}

// Ops.Anim.LFO (v1): only a Time change recomputes; Type picks the handler for the next change

struct Lfo {
    time: PortId,
    wave: PortId,
    phase: PortId,
    amplitude: PortId,
    result: PortId,
}

pub fn lfo(b: &mut Builder) -> Box<dyn Op> {
    Box::new(Lfo {
        time: b.in_float("Time", 0.0),
        wave: b.in_string("Type", "sine"),
        phase: b.in_float("Phase", 0.0),
        amplitude: b.in_float("Amplitude", 1.0),
        result: b.out_number("Result"),
    })
}

impl Op for Lfo {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p != self.time {
            return;
        }
        let t = e.num(self.time) + e.num(self.phase);
        let v = match e.get(self.wave).as_str().as_str() {
            "sine" => (t * std::f64::consts::PI - std::f64::consts::FRAC_PI_2).sin(),
            "ramp up" => (((t + 1.0) * 0.5) % 1.0 - 0.5) * 2.0,
            "ramp down" => (t % 1.0 - 0.5) * -2.0,
            "block" => {
                if (t + 0.5) % 2.0 <= 1.0 { -1.0 } else { 1.0 }
            }
            "triangle" => {
                let mut v = t % 2.0;
                if v > 1.0 {
                    v = 2.0 - v;
                }
                (v - 0.5) * 2.0
            }
            _ => return, // no handler set
        };
        e.set_num(self.result, v * e.num(self.amplitude));
    }
}

// Ops.Anim.LFO_v3: recomputes only when Time changes, with the wave chosen when Type last matched

struct LfoV3 {
    time: PortId,
    speed: PortId,
    wave: PortId,
    phase: PortId,
    range_min: PortId,
    range_max: PortId,
    result: PortId,
    /// the function assigned to time.onChange
    func: &'static str,
}

pub fn lfo_v3(b: &mut Builder) -> Box<dyn Op> {
    let time = b.in_float("Time", 0.0);
    let speed = b.in_float("Frequency", 1.0);
    let wave = b.in_string("Type", "sine");
    let phase = b.in_float("Phase", 0.0);
    let range_min = b.in_float("Range Min", -1.0);
    let range_max = b.in_float("Range Max", 1.0);
    let result = b.out_number("Result");
    Box::new(LfoV3 { time, speed, wave, phase, range_min, range_max, result, func: "sine" })
}

impl Op for LfoV3 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.wave {
            let w = e.get(self.wave).as_str();
            if let Some(f) = ["sine", "triangle", "ramp up", "ramp down", "square"].into_iter().find(|f| *f == w) {
                self.func = f;
            }
        } else if p == self.time {
            let t = e.num(self.time) * e.num(self.speed) + e.num(self.phase);
            let v = match self.func {
                "square" => if (t + 0.5) % 2.0 <= 1.0 { -1.0 } else { 1.0 },
                "ramp up" => ((t + 1.0) % 1.0 - 0.5) * 2.0,
                "ramp down" => (t % 1.0 - 0.5) * -2.0,
                "triangle" => {
                    let mut v = t % 2.0;
                    if v > 1.0 { v = 2.0 - v; }
                    (v - 0.5) * 2.0
                }
                _ => (t * std::f64::consts::PI - std::f64::consts::PI / 2.0).sin(),
            };
            let v = map_range(v, e.num(self.range_min), e.num(self.range_max));
            e.set(self.result, crate::engine::Value::Num(v));
        }
    }
}

// Ops.Anim.Timer_v2 ------------------------------------------------------------------------------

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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Anim.AnimNumber", anim_number);
    r.insert("Ops.Anim.BoolAnim", bool_anim);
    r.insert("Ops.Anim.LFO_v3", lfo_v3);
    r.insert("Ops.Anim.LFO_v4", lfo_v4);
    r.insert("Ops.Anim.LFO", lfo);
    r.insert("Ops.Anim.RandomAnim_v2", random_anim_v2);
    r.insert("Ops.Anim.RandomAnim", random_anim);
    r.insert("Ops.Anim.SimpleAnim_v2", simple_anim_v2);
    r.insert("Ops.Anim.SimpleAnim", simple_anim);
    r.insert("Ops.Anim.SineAnim", sine_anim);
    r.insert("Ops.Anim.Smooth", smooth);
    r.insert("Ops.Anim.Timer_v2", timer_v2);
}
