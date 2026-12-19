//! Anim: keys and a loop mode, evaluated at a time as cables' Anim.getValue does.

use std::cell::{Cell, OnceCell};

use crate::easing;
use crate::key::{cubic_spline, Key};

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

/// Array.prototype.sort is stable, like sort_by
pub(crate) fn sort(keys: &mut [Key]) {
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

    pub(crate) fn built(keys: Vec<Key>, looping: Loop, cached_index: usize) -> Anim {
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

    fn ease(&self, i: usize, t: f64) -> f64 {
        let (k1, k2) = (&self.keys[i], &self.keys[i + 1]);
        match k1.easing {
            easing::ABSOLUTE | easing::CLIP => k1.value,
            easing::CUBICSPLINE => self.spline(i).value_at(k1.time + t * (k2.time - k1.time)),
            e => k1.value + (k2.value - k1.value) * easing::shape(e, t),
        }
    }
}

#[cfg(test)]
mod tests;
