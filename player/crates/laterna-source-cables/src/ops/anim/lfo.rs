//! Ops.Anim.LFO_v4

use crate::engine::{Builder, Engine, Op, PortId};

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
