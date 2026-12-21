//! Band levels (bass, mid, high, all; 0..1 of the loudest of the last seconds, smoothed by attack and release) and hits
//! (a band getting louder fast: the kicks) from samples as they come; an automatic gain and a level meter (`loudness`). No device, no thread of its own, no clock.

mod loudness;

pub use loudness::{AutoGain, Meter};

use std::collections::VecDeque;
use std::sync::Arc;

use rustfft::{num_complex::Complex, Fft, FftPlanner};

const WINDOW: usize = 1024;
/// bass, mid, high, all: Hz
const BANDS: [(f32, f32); 4] = [(30.0, 150.0), (150.0, 2000.0), (2000.0, 12000.0), (30.0, 12000.0)];
/// a sound quieter than this is not turned up
const QUIET: f32 = 0.002;

pub struct Levels {
    rate: f64,
    hop: usize,
    hann: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
    buf: VecDeque<f32>,
    /// samples since the last analysis
    fresh: usize,
    loudest: [f32; 4],
    bands: [f32; 4],
    /// per band (as the levels): how often it hit so far, and what finds the hits
    hits: [i64; 4],
    growth: [Growth; 4],
}

/// How fast a band gets louder, to tell a hit from what goes on all the time.
#[derive(Clone, Copy, Default)]
struct Growth {
    /// its loudness the last two times (a hit takes two to be in the window)
    was: [f32; 2],
    mean: f32,
    top: f32,
    /// seconds since the last hit
    since: f64,
}

impl Growth {
    /// One hop of `dt` seconds: whether the band, `loud` now (1: its loudest), hits.
    fn hit(&mut self, loud: f32, dt: f64) -> bool {
        let grown = (loud - self.was[0]).max(0.0);
        self.was = [self.was[1], loud];
        let usual = self.mean;
        self.mean += (grown - self.mean) * (1.0 - (-dt).exp()) as f32;
        self.top = grown.max(self.top * (-dt / 4.0).exp() as f32);
        self.since += dt;
        let hit = grown > 0.15 && grown > 0.5 * self.top && grown > 3.0 * usual && self.since > 0.12;
        if hit {
            self.since = 0.0;
        }
        hit
    }
}

impl Levels {
    pub fn new(rate: f64) -> Levels {
        Levels {
            rate,
            hop: (rate / 100.0).round().max(1.0) as usize,
            hann: (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()).collect(),
            fft: FftPlanner::new().plan_fft_forward(WINDOW),
            buf: VecDeque::from(vec![0.0; WINDOW]),
            fresh: 0,
            loudest: [QUIET; 4],
            bands: [0.0; 4],
            hits: [0; 4],
            growth: Default::default(),
        }
    }

    /// The sample rate it was made for.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// [bass, mid, high, all], 0..1: 1 = as loud as the loudest of that band in the last seconds.
    pub fn bands(&self) -> [f32; 4] {
        self.bands
    }

    /// Per band: how many hits (sudden rises: kicks, snares) so far.
    pub fn hits(&self) -> [i64; 4] {
        self.hits
    }

    fn per_second(&self) -> f64 {
        self.rate / self.hop as f64
    }

    pub fn push(&mut self, samples: &[f32], attack: f64, release: f64) {
        for s in samples {
            self.buf.pop_front();
            self.buf.push_back(*s);
            self.fresh += 1;
            if self.fresh == self.hop {
                self.fresh = 0;
                self.analyse(attack, release);
            }
        }
    }

    fn analyse(&mut self, attack: f64, release: f64) {
        let mut x: Vec<Complex<f32>> = self.buf.iter().zip(&self.hann).map(|(s, h)| Complex::new(s * h, 0.0)).collect();
        self.fft.process(&mut x);
        let mags: Vec<f32> = x[..WINDOW / 2].iter().map(|c| c.norm() * 4.0 / WINDOW as f32).collect();
        let bin = |hz: f32| ((hz * WINDOW as f32 / self.rate as f32).round() as usize).clamp(1, WINDOW / 2);
        let dt = 1.0 / self.per_second();
        for (k, (from, to)) in BANDS.iter().enumerate() {
            let m = mags[bin(*from)..bin(*to).max(bin(*from) + 1)].iter().map(|m| m * m).sum::<f32>().sqrt();
            self.loudest[k] = m.max(self.loudest[k] * (-dt / 8.0).exp() as f32).max(QUIET);
            let l = m / self.loudest[k];
            self.hits[k] += self.growth[k].hit(l, dt) as i64;
            let t = if l > self.bands[k] { attack } else { release };
            self.bands[k] += (l - self.bands[k]) * (1.0 - (-dt / t.max(1e-4)).exp()) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `n`-th random number (0..1) of `name`: the same in every copy of a patch.
    fn chance(name: &str, n: i64) -> f64 {
        let mut h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Noise 0..1, the same each run.
    fn noise(i: usize) -> f32 {
        chance("noise", i as i64) as f32 * 2.0 - 1.0
    }

    /// Kicks with a click on the beat, a snare on every second, hats between them, a chord and noise underneath. (Without click
    /// and snare the hats are the clearest sound, and the network rightly takes them for the beat.)
    fn music(bpm: f64, secs: f64, rate: f64) -> Vec<f32> {
        (0..(secs * rate) as usize)
            .map(|i| {
                let t = i as f64 / rate;
                let beat = t * bpm / 60.0;
                let since = beat.fract() * 60.0 / bpm;
                let off = (beat + 0.5).fract() * 60.0 / bpm;
                let kick = (std::f64::consts::TAU * (50.0 * since + 4.0 * (1.0 - (-since * 30.0).exp()))).sin() * (-since * 12.0).exp();
                let click = noise(i) as f64 * (-since * 300.0).exp();
                let snare = if beat as i64 % 2 == 1 { noise(i) as f64 * (-since * 20.0).exp() } else { 0.0 };
                let hat = noise(i) as f64 * (-off * 60.0).exp();
                let chord = [220.0, 277.0, 330.0].iter().map(|f| (std::f64::consts::TAU * f * t).sin()).sum::<f64>();
                (0.5 * kick + 0.4 * click + 0.4 * snare + 0.12 * hat + 0.05 * chord) as f32 + 0.01 * noise(i + 7)
            })
            .collect()
    }

    #[test]
    fn silence_is_quiet() {
        let mut d = Levels::new(48000.0);
        d.push(&vec![0.0; 48000 * 9], 0.01, 0.2);
        assert!(d.bands.iter().all(|l| *l < 0.01));
    }

    /// The kicks of a bar are the bass's hits, one each; steady noise has (almost) none.
    #[test]
    fn hits_are_the_kicks() {
        let mut d = Levels::new(48000.0);
        d.push(&music(120.0, 10.0, 48000.0), 0.01, 0.25);
        assert!((18..=21).contains(&d.hits[0]), "{:?}", d.hits);
        let mut d = Levels::new(48000.0);
        d.push(&(0..480_000).map(noise).collect::<Vec<_>>(), 0.01, 0.25);
        assert!(d.hits[3] <= 2, "{:?}", d.hits);
    }

    #[test]
    fn levels_follow_their_band() {
        let mut d = Levels::new(48000.0);
        let tone = |hz: f32, a: f32| (0..24000).map(|i| a * (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin()).collect::<Vec<_>>();
        d.push(&tone(80.0, 0.5), 0.01, 0.1);
        assert!(d.bands[0] > 0.9 && d.bands[2] < 0.5, "{:?}", d.bands);
        d.push(&tone(5000.0, 0.5), 0.01, 0.1);
        assert!(d.bands[2] > 0.9 && d.bands[0] < 0.1, "{:?}", d.bands);
    }

}
