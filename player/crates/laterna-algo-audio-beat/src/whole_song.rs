//! The steady beat of a whole recording: the network's estimates of windows all over it, joined to one straight grid.

use crate::tempo::CLEAR;
use crate::{Estimate, Net, MEMORY};

/// Windows at most: some seconds of work, however long the recording is.
const WINDOWS: usize = 24;
/// Tempos this near (as a part) are the same one.
const SAME: f64 = 0.03;
/// A beat further than this from the grid (in beats) does not count: a break, a part played freely.
const NEAR: f64 = 0.2;

/// A recording's beat, if it keeps its tempo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SongBeat {
    pub bpm: f64,
    /// seconds from the recording's start to its first bar's first beat
    pub first: f64,
}

impl Net {
    /// The beat of `sound` (mono) from its start to its end. None: no clear one.
    pub fn whole_song(&self, sound: &[f32], rate: f64) -> Option<SongBeat> {
        let window = ((MEMORY * rate) as usize).min(sound.len());
        let last = sound.len() - window;
        let count = (last.div_ceil(window.max(1)) + 1).min(WINDOWS);
        let start = |k: usize| if count > 1 { last * k / (count - 1) } else { 0 };
        let heard = (0..count).filter_map(|k| {
            let end = start(k) + window;
            Some(HeardBeat::of(self.estimate(&sound[start(k)..end], rate, None)?, end as f64 / rate))
        });
        join(heard.collect())
    }
}

/// A clear beat in one window.
#[derive(Clone, Copy, PartialEq, Debug)]
struct HeardBeat {
    /// seconds in the recording
    at: f64,
    estimate: Estimate,
}

impl HeardBeat {
    /// The last beat of a window that ends at `end`.
    fn of(estimate: Estimate, end: f64) -> HeardBeat {
        HeardBeat { at: end - estimate.ago, estimate }
    }
}

/// The grid through the clear beats that share a tempo.
fn join(heard: Vec<HeardBeat>) -> Option<SongBeat> {
    let clear: Vec<HeardBeat> = heard.into_iter().filter(|beat| beat.estimate.confidence > CLEAR).collect();
    let agree = |a: &HeardBeat, b: &HeardBeat| (a.estimate.bpm / b.estimate.bpm - 1.0).abs() < SAME;
    let votes = |beat: &HeardBeat| clear.iter().filter(|other| agree(beat, other)).map(|other| other.estimate.confidence).sum::<f64>();
    let from = *clear.iter().max_by(|a, b| votes(a).total_cmp(&votes(b)))?;
    let mut beats: Vec<HeardBeat> = clear.iter().copied().filter(|beat| agree(beat, &from)).collect();
    // outwards from the one most agree with: each step is short enough to count the beats on the way
    beats.sort_by(|a, b| (a.at - from.at).abs().total_cmp(&(b.at - from.at).abs()));
    let mut grid = Line { period: 60.0 / from.estimate.bpm, phase: from.at };
    let mut on_grid: Vec<(f64, HeardBeat)> = vec![];
    for beat in beats {
        let place = grid.place(beat.at);
        if (place - place.round()).abs() < NEAR {
            on_grid.push((place.round(), beat));
            grid = grid.through(&on_grid);
        }
    }
    let bar = 4.0 * grid.period;
    let one = grid.phase + the_one(&on_grid) as f64 * grid.period;
    // (a hair before the start is the start)
    Some(SongBeat { bpm: 60.0 / grid.period, first: ((one + 0.03).rem_euclid(bar) - 0.03).max(0.0) })
}

/// A straight grid of beats: the `n`-th is at `phase + n * period` seconds.
#[derive(Clone, Copy)]
struct Line {
    period: f64,
    phase: f64,
}

impl Line {
    fn place(self, at: f64) -> f64 {
        (at - self.phase) / self.period
    }

    /// The straight line through `beats` (their places and times), least squares; with one beat this one.
    fn through(self, beats: &[(f64, HeardBeat)]) -> Line {
        let count = beats.len() as f64;
        let place = beats.iter().map(|(place, _)| place).sum::<f64>() / count;
        let time = beats.iter().map(|(_, beat)| beat.at).sum::<f64>() / count;
        let variance: f64 = beats.iter().map(|(other, _)| (other - place).powi(2)).sum();
        if variance < 0.5 {
            return self;
        }
        let period = beats.iter().map(|(other, beat)| (other - place) * (beat.at - time)).sum::<f64>() / variance;
        Line { period, phase: time - place * period }
    }
}

/// The place (0..4) of the bars' first beat that most windows heard (none did: the first beat).
fn the_one(beats: &[(f64, HeardBeat)]) -> usize {
    let mut votes = [0; 4];
    for (place, beat) in beats {
        if let Some(in_bar) = beat.estimate.in_bar {
            votes[(*place as i64 - in_bar).rem_euclid(4) as usize] += 1;
        }
    }
    (0..4).rev().max_by_key(|place| votes[*place]).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the network says of a window that ends at `end`, of a song at `bpm` whose bars begin at `first`; `off`: how far its
    /// tempo is beside.
    fn heard(bpm: f64, first: f64, end: f64, off: f64) -> HeardBeat {
        let beat = ((end - first) * bpm / 60.0).floor();
        let at = first + beat * 60.0 / bpm;
        HeardBeat::of(Estimate { bpm: bpm + off, ago: end - at, confidence: 0.8, in_bar: Some(beat as i64 % 4) }, end)
    }

    #[test]
    fn windows_joined_to_one_grid() {
        // each window's tempo is up to 0.4 bpm beside: over five minutes that would be two beats
        let mut windows: Vec<HeardBeat> = (1..=24).map(|k| heard(127.96, 1.3, 12.5 * k as f64, 0.4 * (k as f64).sin())).collect();
        let found = join(windows.clone()).unwrap();
        assert!((found.bpm - 127.96).abs() < 0.001 && (found.first - 1.3).abs() < 0.001, "{found:?}");
        // a break heard at another tempo, one beside the beat, one not clear, bars miscounted once
        windows[4].estimate.bpm = 85.0;
        windows[9].at += 0.23;
        windows[12].estimate.confidence = 0.3;
        windows[12].at += 0.1;
        windows[20].estimate.in_bar = Some(9);
        let found = join(windows).unwrap();
        assert!((found.bpm - 127.96).abs() < 0.01 && (found.first - 1.3).abs() < 0.01, "{found:?}");
        assert_eq!(join(vec![]), None);
    }

    #[test]
    fn the_first_bar() {
        let first = |first: f64| join(vec![heard(120.0, first, 20.0, 0.0), heard(120.0, first, 40.0, 0.0)]).unwrap().first;
        assert!((first(4.5) - 0.5).abs() < 1e-9, "the earliest bar");
        assert_eq!(first(-0.01), 0.0);
        assert!(first(2.0) < 1e-9);
    }
}
