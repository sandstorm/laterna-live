//! `Grid`: the beat that goes on, as its position at one time and a tempo.

/// The beat that goes on: its position `beat` at the time `at`, going on at `bpm`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    bpm: f64,
    at: f64,
    beat: f64,
}

impl Grid {
    /// At the time `at` the beat is at `beat` (0.0, 1.0, … are beats; 0.0, 4.0, … the ones of the bars).
    pub fn new(bpm: f64, at: f64, beat: f64) -> Grid {
        Grid { bpm, at, beat }
    }
    pub fn bpm(&self) -> f64 {
        self.bpm
    }
    /// Where the beat is at the time `t`.
    pub fn beat(&self, t: f64) -> f64 {
        self.beat + (t - self.at) * self.bpm / 60.0
    }
    /// Another tempo from `t` on, at the same position (20..400 bpm).
    pub fn with_tempo(self, t: f64, bpm: f64) -> Grid {
        Grid { bpm: bpm.clamp(20.0, 400.0), at: t, beat: self.beat(t) }
    }
    /// The same tempo, with the beat at `beat` at the time `t`.
    pub fn with_beat_at(self, t: f64, beat: f64) -> Grid {
        Grid { at: t, beat, ..self }
    }
    /// Moved by `by` beats (later: ahead).
    pub fn nudged(self, by: f64) -> Grid {
        Grid { beat: self.beat + by, ..self }
    }
}
