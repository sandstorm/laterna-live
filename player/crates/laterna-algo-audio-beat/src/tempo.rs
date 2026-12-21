//! `Tempo`: the beat that goes on, kept from the network's estimates (`heard`), TAP, a typed tempo, ×2 / ÷2 and
//! RESYNC. An estimate changes it only when it is clear, and a new tempo, phase or one only when several agree.

use crate::{Estimate, Grid};

/// how clear a beat must be to be followed, and to start or change the tempo (noise reaches 0.54; of the estimates on songs
/// below 0.5 half are wrong, above 0.6 one in forty)
pub(crate) const CLEAR: f64 = 0.55;
const SURE: f64 = 0.6;
const BEATS_TO_THE_ONE: f64 = 16.0;
/// a count that acts on the next disagreement: after a new tempo the phase and the one may be anywhere
const AT_ONCE: u32 = u32::MAX - 1;

pub struct Tempo {
    grid: Option<Grid>,
    /// the sound sets it (not TAP or a typed tempo)
    auto: bool,
    /// ×2 / ÷2 on what is detected
    factor: f64,
    confidence: f64,
    taps: Vec<f64>,
    /// estimates in a row that tell another tempo
    other_tempo_heard: u32,
    /// that other tempo
    other_bpm: f64,
    /// estimates in a row that put the beat between the grid's beats
    off_beat_heard: u32,
    /// estimates in a row that have the one elsewhere
    one_elsewhere_heard: u32,
    /// the one was set by hand (`resync`): it stays there
    one_by_hand: bool,
}

impl Default for Tempo {
    fn default() -> Tempo {
        Tempo {
            grid: None,
            auto: true,
            factor: 1.0,
            confidence: 0.0,
            taps: vec![],
            other_tempo_heard: 0,
            other_bpm: 0.0,
            off_beat_heard: 0,
            one_elsewhere_heard: 0,
            one_by_hand: false,
        }
    }
}

impl Tempo {
    /// The beat as it goes on (None: no tempo yet).
    pub fn grid(&self) -> Option<Grid> {
        self.grid
    }

    /// The sound sets the tempo (else TAP or a typed one).
    pub fn auto(&self) -> bool {
        self.auto
    }

    /// How sure the last estimate was, 0..1.
    pub fn confidence(&self) -> f64 {
        self.confidence
    }

    /// The tempo so far as the detector finds it (without ×2 / ÷2).
    pub fn known(&self) -> Option<f64> {
        self.grid.as_ref().filter(|_| self.auto).map(|g| g.bpm() / self.factor)
    }

    /// The sound sets the tempo (on), or TAP and typed tempos do; either way without ×2 / ÷2.
    pub fn set_auto(&mut self, on: bool) {
        self.auto = on;
        self.factor = 1.0;
    }

    /// Another beat from now on, not set by hand: what TAP, ×2 / ÷2 and `resync` then change.
    pub fn go_on_from(&mut self, grid: Grid) {
        self.grid = Some(grid);
    }

    /// The network's estimate at `now` (None: nothing heard).
    pub fn heard(&mut self, estimate: Option<Estimate>, now: f64) {
        self.confidence = estimate.map_or(0.0, |e| e.confidence);
        let Some(e) = estimate.filter(|e| self.auto && e.confidence > CLEAR) else { return };
        let bpm = e.bpm * self.factor;
        let Some(grid) = self.grid else {
            if e.confidence > SURE {
                self.grid = Some(Grid::new(bpm, now - e.ago, e.in_bar.unwrap_or(0) as f64));
                self.one_by_hand = false;
            }
            return;
        };
        self.grid = Some(self.follow(grid, e, bpm, now));
    }

    /// `grid` after the estimate `e` (its tempo × the factor: `bpm`): the tempo, then the beat, then the one.
    fn follow(&mut self, grid: Grid, e: Estimate, bpm: f64, now: f64) -> Grid {
        let Some(grid) = self.follow_tempo(grid, &e, bpm, now) else { return grid };
        let (grid, on_the_beat) = self.follow_beat(grid, &e, now);
        if !on_the_beat {
            return grid;
        }
        self.follow_one(grid, &e, now)
    }

    /// Near the grid's tempo: drawn towards it. Another tempo: taken when it is heard for some estimates in a row,
    /// always the same; None until then (the grid stays as it is).
    fn follow_tempo(&mut self, grid: Grid, e: &Estimate, bpm: f64, now: f64) -> Option<Grid> {
        if (bpm / grid.bpm() - 1.0).abs() <= 0.04 {
            self.other_tempo_heard = 0;
            return Some(grid.with_tempo(now, grid.bpm() + 0.3 * (bpm - grid.bpm())));
        }
        let again = (bpm / self.other_bpm - 1.0).abs() < 0.03;
        self.other_tempo_heard = if again { self.other_tempo_heard + 1 } else { 1 };
        self.other_bpm = bpm;
        if self.other_tempo_heard < 4 || e.confidence < SURE {
            return None;
        }
        self.other_tempo_heard = 0;
        self.off_beat_heard = AT_ONCE;
        self.one_elsewhere_heard = AT_ONCE;
        self.one_by_hand = false;
        Some(grid.with_tempo(now, bpm))
    }

    /// The beat heard near a grid beat: the grid is drawn towards it (true: go on to the one). Between two grid beats
    /// for two estimates in a row: the grid jumps to it.
    fn follow_beat(&mut self, grid: Grid, e: &Estimate, now: f64) -> (Grid, bool) {
        // at ÷2 every second beat heard is a half one
        let unit = self.factor.min(1.0);
        let heard = grid.beat(now - e.ago) / unit;
        let off = (heard.round() - heard) * unit;
        if off.abs() < 0.25 * unit {
            self.off_beat_heard = 0;
            return (grid.nudged(0.3 * off), true);
        }
        self.off_beat_heard += 1;
        if self.off_beat_heard >= 2 {
            self.off_beat_heard = 0;
            return (grid.nudged(off), false);
        }
        (grid, false)
    }

    /// The one of the bar, where the sound has it, after three estimates in a row (not at ×2 / ÷2, whose bars are
    /// others, and not when it was set by hand).
    fn follow_one(&mut self, grid: Grid, e: &Estimate, now: f64) -> Grid {
        let Some(in_bar) = e.in_bar.filter(|_| self.factor == 1.0 && !self.one_by_hand) else { return grid };
        let by = (in_bar - grid.beat(now - e.ago).round() as i64).rem_euclid(4);
        if by == 0 {
            self.one_elsewhere_heard = 0;
            return grid;
        }
        self.one_elsewhere_heard += 1;
        if self.one_elsewhere_heard < 3 {
            return grid;
        }
        self.one_elsewhere_heard = 0;
        grid.nudged(if by == 3 { -1.0 } else { by as f64 })
    }

    /// A typed tempo from `now` on; the sound no longer sets it.
    pub fn set(&mut self, now: f64, bpm: f64) {
        self.auto = false;
        self.grid = Some(match self.grid {
            Some(grid) => grid.with_tempo(now, bpm),
            None => Grid::new(bpm.clamp(20.0, 400.0), now, 0.0),
        });
    }

    /// TAP: the tempo of the last taps (up to 8, none more than 2.5 s apart), the beat on the tap.
    pub fn tap(&mut self, now: f64) {
        if self.taps.last().is_some_and(|t| now - t > 2.5) {
            self.taps.clear();
        }
        self.taps.push(now);
        if self.taps.len() > 8 {
            self.taps.remove(0);
        }
        let count = self.taps.len();
        // a stray tap or two must not turn the sound's tempo off
        let enough = if self.auto && self.grid.is_some() { 4 } else { 2 };
        if count >= enough && now > self.taps[0] {
            self.set(now, 60.0 * (count - 1) as f64 / (now - self.taps[0]));
            self.grid = self.grid.map(|grid| grid.with_beat_at(now, grid.beat(now).round()));
        }
    }

    /// Now is the one.
    pub fn resync(&mut self, now: f64) {
        if let Some(grid) = self.grid {
            self.one_by_hand = true;
            let one = (grid.beat(now) / BEATS_TO_THE_ONE).round() * BEATS_TO_THE_ONE;
            self.grid = Some(grid.with_beat_at(now, one));
        }
    }

    /// ×2 / ÷2 (`by`), within 20..400 bpm.
    pub fn scale(&mut self, now: f64, by: f64) {
        let Some(grid) = self.grid else { return };
        if !(20.0..=400.0).contains(&(grid.bpm() * by)) {
            return;
        }
        let grid = grid.with_tempo(now, grid.bpm() * by);
        self.grid = Some(grid.with_beat_at(now, grid.beat(now) * by));
        if self.auto {
            self.factor *= by;
        }
    }
}
