//! Keyframe animation of port values (cables' Anim / AnimKey, 28 easings, loops, the cubic spline sampled as cables
//! does) and the patch timeline clock (CABLES.Timer, time given as an argument). Ported 1:1 so animated patches
//! evaluate to the same numbers.

use serde_json::Value as Json;
use std::cell::{Cell, OnceCell};
use std::f64::consts::PI;

pub mod easing {
    pub const LINEAR: u32 = 0;
    pub const ABSOLUTE: u32 = 1;
    pub const SMOOTHSTEP: u32 = 2;
    pub const SMOOTHERSTEP: u32 = 3;
    pub const CUBICSPLINE: u32 = 4;
    pub const CUBIC_IN: u32 = 5;
    pub const CUBIC_OUT: u32 = 6;
    pub const CUBIC_INOUT: u32 = 7;
    pub const EXPO_IN: u32 = 8;
    pub const EXPO_OUT: u32 = 9;
    pub const EXPO_INOUT: u32 = 10;
    pub const SIN_IN: u32 = 11;
    pub const SIN_OUT: u32 = 12;
    pub const SIN_INOUT: u32 = 13;
    pub const BACK_IN: u32 = 14;
    pub const BACK_OUT: u32 = 15;
    pub const BACK_INOUT: u32 = 16;
    pub const ELASTIC_IN: u32 = 17;
    pub const ELASTIC_OUT: u32 = 18;
    pub const BOUNCE_IN: u32 = 19;
    pub const BOUNCE_OUT: u32 = 21;
    pub const QUART_IN: u32 = 22;
    pub const QUART_OUT: u32 = 23;
    pub const QUART_INOUT: u32 = 24;
    pub const QUINT_IN: u32 = 25;
    pub const QUINT_OUT: u32 = 26;
    pub const QUINT_INOUT: u32 = 27;
    /// a key that plays another animation ("clip", found by variable name: Key::clip_id);
    /// absolute when the clip can't be found
    pub const CLIP: u32 = 28;
}

/// What happens after the last key (cables' anim.loop).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loop {
    /// hold the last key's value
    #[default]
    Off,
    Repeat,
    /// play backwards every other pass
    Mirror,
    /// repeat, each pass shifted by (last value - first value)
    Offset,
}

impl Loop {
    /// cables' number: 0 off, 1 repeat, 2 mirror, 3 offset; any other number repeats
    pub fn from_cables(n: u32) -> Loop {
        match n {
            0 => Loop::Off,
            2 => Loop::Mirror,
            3 => Loop::Offset,
            _ => Loop::Repeat,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub time: f64,
    pub value: f64,
    pub easing: u32,
    pub cp1: Option<[f64; 2]>,
    pub cp2: Option<[f64; 2]>,
    /// AnimKey.clipId: the patch variable holding the Anim an EASING_CLIP key plays
    pub clip_id: Option<String>,
}

impl Key {
    pub fn new(time: f64, value: f64, easing: u32) -> Key {
        Key { time, value, easing: known_easing(easing), cp1: None, cp2: None, clip_id: None }
    }
}

/// AnimKey.setEasing falls back to linear for unknown ids
fn known_easing(e: u32) -> u32 {
    if e <= 19 || (21..=28).contains(&e) { e } else { easing::LINEAR }
}

/// Keys and a loop mode, fixed once built: a change builds a new Anim.
#[derive(Clone, Debug, Default)]
pub struct Anim {
    keys: Vec<Key>,
    looping: Loop,
    /// AnimKey.bezAn per key: a CUBICSPLINE key's sampled curve, built on first use
    bez: Vec<OnceCell<Anim>>,
    /// Anim._cachedIndex: the key found last time, where the next lookup starts
    cached_index: Cell<usize>,
}

fn num(v: Option<&Json>) -> Option<f64> {
    match v? {
        Json::Number(n) => n.as_f64(),
        Json::Bool(b) => Some(*b as u8 as f64),
        Json::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn pair(v: Option<&Json>) -> Option<[f64; 2]> {
    let a = v?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

/// Array.prototype.sort is stable, like sort_by
fn sort(keys: &mut [Key]) {
    if keys.windows(2).any(|w| w[0].time > w[1].time) {
        keys.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    }
}

impl Anim {
    /// The keys in any order (sorted here; equal times keep their order). A CUBICSPLINE key without
    /// control points gets the ones cables gives a new key: ±min(spacing of the keys before it around
    /// time 0, 0.5) (setEasing runs before the key has its time).
    pub fn new(keys: Vec<Key>, looping: Loop) -> Anim {
        let mut a = Anim::default();
        for mut key in keys {
            if key.easing == easing::CUBICSPLINE && key.cp1.is_none() {
                let index = a.key_index(0.0);
                let xx = if index >= 1 { (0.0 - a.keys[index - 1].time) / 2.0 } else { 0.5 };
                let x2 = a.keys.get(index + 1).map_or(0.5, |k| (k.time - 0.0) / 2.0);
                let m = xx.min(x2);
                key.cp1 = Some([-m, 0.0]);
                key.cp2 = Some([m, 0.0]);
            }
            a.keys.push(key);
        }
        sort(&mut a.keys);
        Anim::built(a.keys, looping, 0)
    }

    /// One key at time 0: `value` at every time (Anim.setValue(0, value) on an empty Anim)
    pub fn constant(value: f64) -> Anim {
        Anim::built(vec![Key::new(0.0, value, easing::LINEAR)], Loop::Off, 0)
    }

    /// Anim.deserialize({keys: [{t, v, e, cp1, cp2, clipId}], loop})
    pub fn from_json(obj: &Json) -> Anim {
        let looping = match obj.get("loop") {
            Some(Json::Bool(b)) => *b as u32,
            v => num(v).unwrap_or(0.0) as u32,
        };
        // keys may be an array or an object with numeric keys ("for (const ani in obj.keys)")
        let json_keys: Vec<&Json> = match obj.get("keys") {
            Some(Json::Array(k)) => k.iter().collect(),
            Some(Json::Object(m)) => m.values().collect(),
            _ => vec![],
        };
        let mut keys = vec![];
        for k in json_keys {
            let e = num(k.get("e")).unwrap_or(0.0) as u32;
            let mut key = Key::new(0.0, 0.0, e);
            key.time = num(k.get("t")).or_else(|| num(k.get("time"))).unwrap_or(0.0);
            key.value = num(k.get("v")).or_else(|| num(k.get("value"))).unwrap_or(0.0);
            if k.get("cp1").is_some() {
                key.cp1 = pair(k.get("cp1"));
                key.cp2 = pair(k.get("cp2"));
            }
            // AnimKey.set: "if (obj.clipId) this.clipId = obj.clipId"
            key.clip_id = k.get("clipId").and_then(|c| c.as_str()).filter(|c| !c.is_empty()).map(String::from);
            keys.push(key);
        }
        sort(&mut keys);
        Anim::built(keys, Loop::from_cables(looping), 0)
    }

    fn built(keys: Vec<Key>, looping: Loop, cached_index: usize) -> Anim {
        Anim { bez: keys.iter().map(|_| OnceCell::new()).collect(), keys, looping, cached_index: Cell::new(cached_index) }
    }

    /// The same keys with another loop mode
    pub fn with_looping(&self, looping: Loop) -> Anim {
        Anim { looping, ..self.clone() }
    }

    /// The same loop mode with other keys, taken in the given order without sorting, as when cables
    /// ops edit `anim.keys[i]` in place (the next lookup starts where the last one ended, as there)
    pub fn with_keys(&self, keys: Vec<Key>) -> Anim {
        Anim::built(keys, self.looping, self.cached_index.get())
    }

    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    pub fn looping(&self) -> Loop {
        self.looping
    }

    pub fn length_loop(&self) -> f64 {
        if self.keys.len() < 2 { 0.0 } else { self.keys[self.keys.len() - 1].time - self.keys[0].time }
    }

    /// Anim.getKeyIndex(time)
    pub fn key_index(&self, time: f64) -> usize {
        let mut index = 0;
        let mut start = 0;
        let cached = self.cached_index.get();
        if cached != 0 && self.keys.len() > cached && time >= self.keys[cached].time {
            start = cached;
        }
        for i in start..self.keys.len() {
            if time >= self.keys[i].time {
                index = i;
            }
            if self.keys[i].time > time {
                if time != 0.0 {
                    self.cached_index.set(index);
                }
                return index;
            }
        }
        index
    }

    /// Anim.getValue(time); EASING_CLIP keys hold their value (see `value_at_with`)
    pub fn value_at(&self, time: f64) -> f64 {
        self.value_at_with(time, &mut |_, _| None)
    }

    /// Anim.getLength(): time of the last key (0 without keys)
    pub fn length(&self) -> f64 {
        self.keys.last().map(|k| k.time).unwrap_or(0.0)
    }
    /// Anim.getLoopIndex(time)
    pub fn loop_index(&self, time: f64) -> f64 {
        if self.keys.len() < 2 { 0.0 } else { (time - self.keys[0].time) / self.length_loop() }
    }
    /// Anim.hasEnded(time)
    pub fn has_ended(&self, time: f64) -> bool {
        self.keys.last().map(|k| k.time <= time).unwrap_or(true)
    }
    /// some EASING_CLIP key names a clip
    pub fn has_clips(&self) -> bool {
        self.keys.iter().any(|k| k.easing == easing::CLIP && k.clip_id.is_some())
    }

    /// Anim.getValue(time). `clip(clip_id, perc)` returns what an EASING_CLIP key's clip plays
    /// `perc` of the way to the next key (clip.getValue(perc * clip.getLength())), or None when
    /// the variable holds no Anim; the key then holds its value (easeAbsolute).
    pub fn value_at_with(&self, time: f64, clip: &mut dyn FnMut(&str, f64) -> Option<f64>) -> f64 {
        let n = self.keys.len();
        if n == 0 {
            return 0.0;
        }
        let mut time = time;
        let mut val_add = 0.0;
        let (first, last) = (self.keys[0].time, self.keys[n - 1].time);
        if self.looping == Loop::Off && time > last {
            return self.keys[n - 1].value;
        }
        if time < first {
            return self.keys[0].value;
        }
        if self.looping != Loop::Off && n > 1 && time > last {
            let len = self.length_loop();
            let current_loop = (time - first) / len;
            time = (time - first) % len; // JS % on floats: truncated remainder, like Rust's
            if self.looping == Loop::Mirror {
                if current_loop.floor() as i64 % 2 == 1 {
                    time = len - time;
                }
            } else if self.looping == Loop::Offset {
                val_add = (self.keys[n - 1].value - self.keys[0].value) * current_loop.floor();
            }
            time += first;
        }
        let index = self.key_index(time);
        if index >= n - 1 {
            return self.keys[n - 1].value;
        }
        let perc = (time - self.keys[index].time) / (self.keys[index + 1].time - self.keys[index].time);
        if self.keys[index].easing == easing::CLIP {
            if let Some(id) = &self.keys[index].clip_id {
                if let Some(v) = clip(id, perc) {
                    return v;
                }
            }
        }
        self.ease(index, perc) + val_add
    }

    /// AnimKey.bezAn: the curve between keys i and i + 1, sampled at 32 points (Anim.setValue each)
    fn spline(&self, i: usize) -> &Anim {
        self.bez[i].get_or_init(|| {
            let mut keys: Vec<Key> = vec![];
            let samples = 30;
            for s in 0..=samples + 1 {
                let [x, y] = cubic_spline(s as f64 / samples as f64, &self.keys[i], &self.keys[i + 1]);
                if let Some(k) = keys.iter_mut().find(|k| k.time == x) {
                    k.value = y;
                } else {
                    keys.push(Key::new(x, y, easing::LINEAR));
                }
                sort(&mut keys);
            }
            Anim::built(keys, Loop::Off, 0)
        })
    }

    fn ease(&self, i: usize, mut t: f64) -> f64 {
        use easing::*;
        let (k1, k2) = (&self.keys[i], &self.keys[i + 1]);
        match k1.easing {
            ABSOLUTE | CLIP => return k1.value,
            SMOOTHSTEP => {
                let x = t.clamp(0.0, 1.0);
                t = x * x * (3.0 - 2.0 * x);
            }
            SMOOTHERSTEP => {
                let x = t.clamp(0.0, 1.0);
                t = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
            }
            CUBICSPLINE => return self.spline(i).value_at(k1.time + t * (k2.time - k1.time)),
            CUBIC_IN => t = t * t * t,
            CUBIC_OUT => {
                t -= 1.0;
                t = t * t * t + 1.0;
            }
            CUBIC_INOUT => {
                t *= 2.0;
                if t < 1.0 {
                    t = 0.5 * t * t * t;
                } else {
                    t -= 2.0;
                    t = 0.5 * (t * t * t + 2.0);
                }
            }
            EXPO_IN => t = 2f64.powf(10.0 * (t - 1.0)),
            EXPO_OUT => t = -(2f64.powf(-10.0 * t)) + 1.0,
            EXPO_INOUT => {
                t *= 2.0;
                if t < 1.0 {
                    t = 0.5 * 2f64.powf(10.0 * (t - 1.0));
                } else {
                    t -= 1.0;
                    t = 0.5 * (-(2f64.powf(-10.0 * t)) + 2.0);
                }
            }
            SIN_IN => t = -(t * PI / 2.0).cos() + 1.0,
            SIN_OUT => t = (t * PI / 2.0).sin(),
            SIN_INOUT => t = -0.5 * ((PI * t).cos() - 1.0),
            BACK_IN => {
                let s = 1.70158;
                t = t * t * ((s + 1.0) * t - s);
            }
            BACK_OUT => {
                let s = 1.70158;
                t -= 1.0;
                t = t * t * ((s + 1.0) * t + s) + 1.0;
            }
            BACK_INOUT => {
                let s = 1.70158 * 1.525;
                t *= 2.0;
                if t < 1.0 {
                    t = 0.5 * (t * t * ((s + 1.0) * t - s));
                } else {
                    t -= 2.0;
                    t = 0.5 * (t * t * ((s + 1.0) * t + s) + 2.0);
                }
            }
            ELASTIC_IN => t = elastic(t, false),
            ELASTIC_OUT => t = elastic(t, true),
            // cables uses the same (out) bounce curve for both
            BOUNCE_IN | BOUNCE_OUT => t = bounce(t),
            QUART_IN => t = t * t * t * t,
            QUART_OUT => {
                t -= 1.0;
                t = -(t * t * t * t - 1.0);
            }
            QUART_INOUT => {
                t /= 0.5;
                if t < 1.0 {
                    t = 0.5 * t * t * t * t;
                } else {
                    t -= 2.0;
                    t = -0.5 * (t * t * t * t - 2.0);
                }
            }
            QUINT_IN => t = t * t * t * t * t,
            QUINT_OUT => {
                t -= 1.0;
                t = t * t * t * t * t + 1.0;
            }
            QUINT_INOUT => {
                t /= 0.5;
                if t < 1.0 {
                    t = 0.5 * t * t * t * t * t;
                } else {
                    t -= 2.0;
                    t = 0.5 * (t * t * t * t * t + 2.0);
                }
            }
            _ => {}
        }
        linear(t, k1, k2)
    }
}

fn linear(t: f64, k1: &Key, k2: &Key) -> f64 {
    k1.value + (k2.value - k1.value) * t
}

fn bounce(mut t: f64) -> f64 {
    if t < 1.0 / 2.75 {
        7.5625 * t * t
    } else if t < 2.0 / 2.75 {
        t -= 1.5 / 2.75;
        7.5625 * t * t + 0.75
    } else if t < 2.5 / 2.75 {
        t -= 2.25 / 2.75;
        7.5625 * t * t + 0.9375
    } else {
        t -= 2.625 / 2.75;
        7.5625 * t * t + 0.984375
    }
}

fn elastic(t: f64, out: bool) -> f64 {
    if t == 0.0 {
        return 0.0;
    }
    if t == 1.0 {
        return 1.0;
    }
    let p = 0.3;
    let s = p / (2.0 * PI) * (1.0f64).asin();
    if out {
        2f64.powf(-10.0 * t) * ((t - s) * (2.0 * PI) / p).sin() + 1.0
    } else {
        let t = t - 1.0;
        -(2f64.powf(10.0 * t) * ((t - s) * (2.0 * PI) / p).sin())
    }
}

/// AnimKey.cubicSpline: point on the bezier between two keys (defaults fill missing handles)
fn cubic_spline(t: f64, k1: &Key, k2: &Key) -> [f64; 2] {
    let ti = 1.0 - t;
    let (c0, c1, c2, c3) = (ti * ti * ti, 3.0 * ti * ti * t, 3.0 * ti * t * t, t * t * t);
    let k1cp2 = k1.cp2.unwrap_or([0.5, 0.0]);
    let k2cp1 = k2.cp1.unwrap_or([-0.5, 0.0]);
    let x1 = (k1cp2[0] + k1.time).min(k2.time);
    let xp = (k2cp1[0] + k2.time).max(k1.time);
    let x = c0 * k1.time + c1 * x1 + c2 * xp + c3 * k2.time;
    let y = c0 * k1.value + c1 * (k1cp2[1] + k1.value) + c2 * (k2cp1[1] + k2.value) + c3 * k2.value;
    [x, y]
}

/// CABLES.Timer: the patch timeline clock (patch.timer). Times in seconds.
#[derive(Clone, Debug)]
pub struct Timer {
    time_start: f64,
    time_offset: f64,
    current: f64,
    last: f64,
    paused: bool,
    delay: f64,
    /// timer.overwriteTime (>= 0 overrides the clock)
    overwrite: f64,
    ts: f64,
}

impl Default for Timer {
    fn default() -> Self {
        Timer { time_start: 0.0, time_offset: 0.0, current: 0.0, last: 0.0, paused: true, delay: 0.0, overwrite: -1.0, ts: 0.0 }
    }
}

impl Timer {
    fn now(&self) -> f64 {
        self.ts
    }
    fn raw(&mut self) -> f64 {
        self.last = self.now() - self.time_start;
        self.last + self.time_offset
    }
    /// timer.update(timestamp)
    pub fn update(&mut self, now: f64) {
        self.ts = now;
        if !self.paused {
            self.current = self.raw();
        }
    }
    pub fn time(&self) -> f64 {
        if self.overwrite >= 0.0 { self.overwrite - self.delay } else { self.current - self.delay }
    }
    pub fn is_playing(&self) -> bool {
        !self.paused
    }
    /// timer.overwriteTime: `time()` is `t` from now on, if it is >= 0 (None: the clock's again).
    pub fn overwrite(&mut self, t: Option<f64>) {
        self.overwrite = t.unwrap_or(-1.0);
    }
    pub fn play(&mut self) {
        self.time_start = self.now();
        self.paused = false;
    }
    /// play() at an explicit clock reading (the patch constructor's performance.now())
    pub fn play_at(&mut self, now: f64) {
        self.ts = now;
        self.play();
    }
    /// timer.togglePlay()
    pub fn toggle_play(&mut self) {
        if self.paused { self.play() } else { self.pause() }
    }
    pub fn pause(&mut self) {
        self.time_offset = self.current;
        self.paused = true;
    }
    /// timer.setTime(t)
    pub fn set_time(&mut self, t: f64) {
        let t = t.max(0.0);
        self.time_start = self.now();
        self.time_offset = t;
        self.current = t;
    }
    pub fn set_delay(&mut self, d: f64) {
        self.delay = d;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anim(keys: &[(f64, f64, u32)], looping: Loop) -> Anim {
        Anim::new(keys.iter().map(|&(t, v, e)| Key::new(t, v, e)).collect(), looping)
    }

    #[test]
    fn linear_and_clamping() {
        let a = anim(&[(1.0, 10.0, 0), (3.0, 30.0, 0)], Loop::Off);
        assert_eq!(a.value_at(0.0), 10.0);
        assert_eq!(a.value_at(2.0), 20.0);
        assert_eq!(a.value_at(5.0), 30.0);
    }

    #[test]
    fn loops() {
        let a = anim(&[(0.0, 0.0, 0), (1.0, 1.0, 0)], Loop::Repeat);
        assert!((a.value_at(1.25) - 0.25).abs() < 1e-12);
        assert!((a.with_looping(Loop::Mirror).value_at(1.25) - 0.75).abs() < 1e-12);
        assert!((a.with_looping(Loop::Offset).value_at(2.5) - 2.5).abs() < 1e-12);
    }

    #[test]
    fn absolute_holds() {
        let a = anim(&[(0.0, 5.0, easing::ABSOLUTE), (1.0, 9.0, 0)], Loop::Off);
        assert_eq!(a.value_at(0.99), 5.0);
    }

    #[test]
    fn constant() {
        let a = Anim::constant(4.0);
        assert_eq!((a.value_at(-1.0), a.value_at(0.0), a.value_at(9.0)), (4.0, 4.0, 4.0));
    }

    #[test]
    fn clip_keys() {
        let mut keys = vec![Key::new(1.0, 5.0, easing::CLIP), Key::new(3.0, 9.0, 0)];
        keys[0].clip_id = Some("_clipx".into());
        let a = Anim::new(keys, Loop::Off);
        // the clip plays over the key's span; without one the key holds its value
        assert_eq!(a.value_at_with(2.5, &mut |id, perc| (id == "_clipx").then_some(perc * 10.0)), 7.5);
        assert_eq!(a.value_at_with(2.5, &mut |_, _| None), 5.0);
        assert_eq!(a.value_at(2.5), 5.0);
        assert_eq!(a.loop_index(2.0), 0.5);
        assert_eq!(a.length(), 3.0);
        assert!(a.has_ended(3.0) && !a.has_ended(2.9));
    }

    #[test]
    fn spline_hits_keys() {
        let a = anim(&[(0.0, 0.0, easing::CUBICSPLINE), (2.0, 4.0, 0)], Loop::Off);
        assert!(a.value_at(0.001).abs() < 0.05);
        assert!((a.value_at(1.0) - 2.0).abs() < 0.05);
    }
}
