//! The even beat that fits the network's beat chances best: many of the likely beats on it, and few of its own places
//! without one (so neither half nor double the tempo fits as well); then where the bar's one is.

use crate::net::FPS;
use crate::Estimate;

/// a beat this far (s) from the grid is not on it
const NEAR: f64 = 0.045;

/// `beats`, `ones`: per frame, how likely a beat and a bar's first beat is. `known`: the tempo so far.
pub(crate) fn fit(beats: &[f32], ones: &[f32], known: Option<f64>) -> Option<Estimate> {
    let peaks = peaks(beats);
    if peaks.len() < 5 {
        return None;
    }
    let length = beats.len() as f64 / FPS;
    let all: f64 = peaks.iter().map(|p| p.1).sum();
    let (period, phase) = search(&peaks, length, all, known)?;
    let (period, phase) = refine(&peaks, period, phase)?;
    let on: f64 = peaks.iter().filter(|p| off(p.0, phase, period).abs() < NEAR).map(|p| p.1).sum();
    let last = phase + ((length - phase) / period).floor() * period;
    Some(Estimate {
        bpm: 60.0 / period,
        ago: length - last,
        confidence: (2.0 * on / (all + length / period)).min(1.0),
        in_bar: place_in_bar(ones, last, period),
    })
}

/// The likely beats: where (s, between the frames), how likely.
fn peaks(beats: &[f32]) -> Vec<(f64, f64)> {
    let n = beats.len();
    // highest within ±3 frames (the first of equal ones)
    let is_peak = |i: usize| {
        let around = i.saturating_sub(3)..(i + 4).min(n);
        beats[i] > 0.2 && around.into_iter().all(|j| beats[j] < beats[i] || j >= i && beats[j] == beats[i])
    };
    let at = |j: usize| beats.get(j).copied().unwrap_or(0.0) as f64;
    (0..n)
        .filter(|&i| is_peak(i))
        .map(|i| {
            // the top of the parabola through the peak and its neighbours
            let (a, b, c) = (if i > 0 { at(i - 1) } else { 0.0 }, at(i), at(i + 1));
            let bend = a - 2.0 * b + c;
            let off = if bend < -1e-9 { (0.5 * (a - c) / bend).clamp(-0.5, 0.5) } else { 0.0 };
            ((i as f64 + off) / FPS, b)
        })
        .collect()
}

/// The best (period, phase) of 55..215 bpm, the phase on one of the peaks.
fn search(peaks: &[(f64, f64)], length: f64, all: f64, known: Option<f64>) -> Option<(f64, f64)> {
    let mut best = (0.0, 0.0, 0.0); // score, period, phase
    let mut bpm = 55.0;
    while bpm < 215.0 {
        let period = 60.0 / bpm;
        let places = length / period;
        // a little rather the tempo so far, else one people count along
        let liked = if known.is_some_and(|k| (bpm / k - 1.0f64).abs() < 0.03) {
            1.2
        } else {
            (-0.5 * ((bpm / 125.0f64).log2() / 1.2).powi(2)).exp()
        };
        for &(from, _) in peaks {
            let on: f64 = peaks.iter().map(|&(t, w)| w * (1.0 - (off(t, from, period) / NEAR).powi(2)).max(0.0)).sum();
            let score = 2.0 * on / (all + places) * liked;
            if score > best.0 {
                best = (score, period, from);
            }
        }
        bpm *= 1.003;
    }
    let (_, period, phase) = best;
    (period != 0.0).then_some((period, phase))
}

/// Exactly: the straight line (weighted least squares) through the beats on the grid, three times.
fn refine(peaks: &[(f64, f64)], mut period: f64, mut phase: f64) -> Option<(f64, f64)> {
    for _ in 0..3 {
        // (the grid place's number, time, weight)
        let on: Vec<(f64, f64, f64)> = peaks
            .iter()
            .filter(|p| off(p.0, phase, period).abs() < NEAR)
            .map(|&(t, w)| (((t - phase) / period).round(), t, w))
            .collect();
        let weight: f64 = on.iter().map(|p| p.2).sum();
        let mean_place = on.iter().map(|p| p.2 * p.0).sum::<f64>() / weight;
        let mean_time = on.iter().map(|p| p.2 * p.1).sum::<f64>() / weight;
        let variance: f64 = on.iter().map(|p| p.2 * (p.0 - mean_place).powi(2)).sum();
        if on.len() < 4 || variance < 1e-9 {
            return None;
        }
        period = on.iter().map(|p| p.2 * (p.0 - mean_place) * (p.1 - mean_time)).sum::<f64>() / variance;
        phase = mean_time - mean_place * period;
    }
    Some((period, phase))
}

/// Which beat of the bar of four the `last` one is (0: the one), when the network is sure.
fn place_in_bar(ones: &[f32], last: f64, period: f64) -> Option<i64> {
    let n = ones.len();
    let mut bar = [0.0f64; 4];
    let mut k = 0;
    while last - k as f64 * period >= 0.0 {
        let i = ((last - k as f64 * period) * FPS).round() as usize;
        bar[k % 4] += (i.saturating_sub(2)..(i + 3).min(n)).map(|j| ones[j] as f64).fold(0.0, f64::max);
        k += 1;
    }
    let first = (0..4).max_by(|a, b| bar[*a].total_cmp(&bar[*b])).unwrap();
    let sure = bar[first] > 0.6 * bar.iter().sum::<f64>() && bar[first] > 1.0;
    sure.then_some(first as i64)
}

/// How far `t` is from the nearest place of the grid.
fn off(t: f64, phase: f64, period: f64) -> f64 {
    let k = (t - phase) / period;
    (k - k.round()) * period
}
