//! `BeatGrid`: where a song's beats are: a steady tempo from its first bar on, and beats the operator pinned where the
//! song does not keep it.

use serde::{Deserialize, Serialize};

/// A beat put where it is in the song by hand.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Pin {
    /// counted from the first bar's first beat, 0
    pub beat: u32,
    /// seconds in the song's file
    pub at: f64,
}

/// A song's beats, in seconds of its file; bars have four.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BeatGrid {
    pub bpm: f64,
    /// the first bar's first beat
    pub first: f64,
    /// by time; between two the beats are even, after the last the tempo goes on
    #[serde(default)]
    pub pins: Vec<Pin>,
}

const TEMPO: std::ops::RangeInclusive<f64> = 30.0..=300.0;

impl BeatGrid {
    /// The beat at `at` seconds of the file: 4.5 is half a beat into the second bar (before the first bar: below 0).
    pub fn beat(&self, at: f64) -> f64 {
        let (from, to) = self.around(|pin| pin.at <= at);
        from.beat as f64 + (at - from.at) / self.seconds_per_beat(from, to)
    }

    /// When `beat` is, in seconds of the file.
    pub fn time(&self, beat: f64) -> f64 {
        let (from, to) = self.around(|pin| pin.beat as f64 <= beat);
        from.at + (beat - from.beat as f64) * self.seconds_per_beat(from, to)
    }

    /// The tempo at `at` seconds of the file (between two pins: theirs).
    pub fn bpm_at(&self, at: f64) -> f64 {
        let (from, to) = self.around(|pin| pin.at <= at);
        60.0 / self.seconds_per_beat(from, to)
    }

    /// The last fixed beat that is `before`, and the next one. Before the first bar: that, and no next one.
    fn around(&self, before: impl Fn(&Pin) -> bool) -> (Pin, Option<Pin>) {
        let first = Pin { beat: 0, at: self.first };
        if !before(&first) {
            return (first, None);
        }
        let passed = self.pins.iter().take_while(|pin| before(pin)).count();
        (passed.checked_sub(1).map_or(first, |i| self.pins[i]), self.pins.get(passed).copied())
    }

    fn seconds_per_beat(&self, from: Pin, to: Option<Pin>) -> f64 {
        to.map_or(60.0 / self.bpm, |to| (to.at - from.at) / (to.beat - from.beat) as f64)
    }

    /// Only what makes sense: a tempo of 30..300, pins that go forward in beats and time.
    pub(super) fn cleaned(mut self) -> BeatGrid {
        let bpm = if self.bpm.is_finite() { self.bpm.clamp(*TEMPO.start(), *TEMPO.end()) } else { 120.0 };
        let first = if self.first.is_finite() { self.first } else { 0.0 };
        self.pins.sort_by_key(|pin| pin.beat);
        let mut last = Pin { beat: 0, at: first };
        self.pins.retain(|pin| {
            let forward = pin.beat > last.beat && pin.at.is_finite() && pin.at > last.at;
            if forward {
                last = *pin;
            }
            forward
        });
        BeatGrid { bpm, first, pins: self.pins }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_and_pinned() {
        // 120 bpm; the bar at beat 8 comes half a second late
        let g = BeatGrid { bpm: 120.0, first: 1.0, pins: vec![Pin { beat: 4, at: 3.0 }, Pin { beat: 8, at: 5.5 }] };
        for (beat, at) in [(-2.0, 0.0), (0.0, 1.0), (1.0, 1.5), (4.0, 3.0), (6.0, 4.25), (8.0, 5.5), (10.0, 6.5)] {
            assert_eq!((g.beat(at), g.time(beat)), (beat, at));
        }
        assert_eq!([g.bpm_at(0.0), g.bpm_at(4.0), g.bpm_at(9.0)], [120.0, 96.0, 120.0]);
    }

    #[test]
    fn cleaned_goes_forward() {
        let pins = vec![Pin { beat: 8, at: 2.0 }, Pin { beat: 4, at: 3.0 }, Pin { beat: 0, at: 9.0 }, Pin { beat: 12, at: 7.0 }];
        let g = BeatGrid { bpm: 1000.0, first: f64::NAN, pins }.cleaned();
        assert_eq!((g.bpm, g.first, g.pins), (300.0, 0.0, vec![Pin { beat: 4, at: 3.0 }, Pin { beat: 12, at: 7.0 }]));
    }
}
