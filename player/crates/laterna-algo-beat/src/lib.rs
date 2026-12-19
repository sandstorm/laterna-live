//! Tempo, bar and band levels from sound: samples in, numbers out. No device, no thread of its own, no clock: every
//! time is an argument.
//!
//! - **`Detector`**: band levels (bass, mid, high, all; 0..1 of the loudest of the last seconds, smoothed by attack and
//!   release) and hits (a band getting louder fast: the kicks) from samples as they come.
//! - **`Net`**: the tempo and the beat in the last seconds of sound (`MEMORY`), by the small "Beat This!" network
//!   (models/README.md): an `Estimate`.
//! - **`Tempo`**: the beat that goes on (`Grid`: its position at a time), from estimates (`heard`), TAP, a typed tempo,
//!   ×2 / ÷2 and RESYNC (now is the one). Without a clear beat the last tempo goes on.

use std::collections::VecDeque;
use std::sync::Arc;

use rustfft::{num_complex::Complex, Fft, FftPlanner};

mod net;
pub use net::Net;

const WINDOW: usize = 1024;
/// seconds of sound the tempo is looked for in
pub const MEMORY: f64 = 12.0;
/// bass, mid, high, all: Hz
const BANDS: [(f32, f32); 4] = [(30.0, 150.0), (150.0, 2000.0), (2000.0, 12000.0), (30.0, 12000.0)];
/// a sound quieter than this is not turned up
const QUIET: f32 = 0.002;
/// how clear a beat must be to be followed, and to start or change the tempo (noise reaches 0.54; of the estimates on songs
/// below 0.5 half are wrong, above 0.6 one in forty)
const CLEAR: f64 = 0.55;
const SURE: f64 = 0.6;
const BEATS_TO_THE_ONE: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub bpm: f64,
    /// the last beat was so many seconds before the newest sample
    pub ago: f64,
    /// 0..1
    pub confidence: f64,
    /// that beat's place in its bar of four (0: the one), if it is clear
    pub in_bar: Option<i64>,
}

pub struct Detector {
    pub rate: f64,
    hop: usize,
    hann: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
    buf: VecDeque<f32>,
    /// samples since the last analysis
    fresh: usize,
    loudest: [f32; 4],
    pub levels: [f32; 4],
    /// per band (as the levels): how often it hit so far, and what finds the hits
    pub hits: [i64; 4],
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

impl Detector {
    pub fn new(rate: f64) -> Detector {
        Detector {
            rate,
            hop: (rate / 100.0).round().max(1.0) as usize,
            hann: (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()).collect(),
            fft: FftPlanner::new().plan_fft_forward(WINDOW),
            buf: VecDeque::from(vec![0.0; WINDOW]),
            fresh: 0,
            loudest: [QUIET; 4],
            levels: [0.0; 4],
            hits: [0; 4],
            growth: Default::default(),
        }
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
            let t = if l > self.levels[k] { attack } else { release };
            self.levels[k] += (l - self.levels[k]) * (1.0 - (-dt / t.max(1e-4)).exp()) as f32;
        }
    }
}

/// The beat that goes on: its position `beat` at the time `at`.
#[derive(Clone, Copy)]
pub struct Grid {
    pub bpm: f64,
    pub at: f64,
    pub beat: f64,
}

impl Grid {
    pub fn beat(&self, t: f64) -> f64 {
        self.beat + (t - self.at) * self.bpm / 60.0
    }
    /// Another tempo from `t` on, at the same position.
    pub fn tempo(&mut self, t: f64, bpm: f64) {
        self.beat = self.beat(t);
        self.at = t;
        self.bpm = bpm.clamp(20.0, 400.0);
    }
}

pub struct Tempo {
    pub grid: Option<Grid>,
    /// the sound sets it (not TAP or a typed tempo)
    pub auto: bool,
    /// ×2 / ÷2 on what is detected
    pub factor: f64,
    pub confidence: f64,
    taps: Vec<f64>,
    /// estimates in a row that tell another tempo / another phase
    other: (u32, u32),
    /// that other tempo
    other_bpm: f64,
    /// estimates in a row that have the one elsewhere
    other_one: u32,
    /// the operator said where the one is: it stays there
    one_by_hand: bool,
}

impl Default for Tempo {
    fn default() -> Tempo {
        Tempo { grid: None, auto: true, factor: 1.0, confidence: 0.0, taps: vec![], other: (0, 0), other_bpm: 0.0, other_one: 0, one_by_hand: false }
    }
}

impl Tempo {
    /// The tempo so far as the detector finds it (without ×2 / ÷2).
    pub fn known(&self) -> Option<f64> {
        self.grid.as_ref().filter(|_| self.auto).map(|g| g.bpm / self.factor)
    }

    pub fn heard(&mut self, e: Option<Estimate>, now: f64) {
        self.confidence = e.map_or(0.0, |e| e.confidence);
        let Some(e) = e.filter(|e| self.auto && e.confidence > CLEAR) else { return };
        let bpm = e.bpm * self.factor;
        let Some(g) = &mut self.grid else {
            if e.confidence > SURE {
                self.grid = Some(Grid { bpm, at: now - e.ago, beat: e.in_bar.unwrap_or(0) as f64 });
                self.one_by_hand = false;
            }
            return;
        };
        // at ÷2 every second beat heard is a half one
        let unit = self.factor.min(1.0);
        if (bpm / g.bpm - 1.0).abs() > 0.04 {
            // another one only when it is heard for some seconds, always the same
            let again = (bpm / self.other_bpm - 1.0).abs() < 0.03;
            self.other.0 = if again { self.other.0 + 1 } else { 1 };
            self.other_bpm = bpm;
            if self.other.0 < 4 || e.confidence < SURE {
                return;
            }
            g.tempo(now, bpm);
            self.other = (0, u32::MAX - 1);
            (self.other_one, self.one_by_hand) = (u32::MAX - 1, false);
        } else {
            self.other.0 = 0;
            g.tempo(now, g.bpm + 0.3 * (bpm - g.bpm));
        }
        let b = g.beat(now - e.ago) / unit;
        let off = (b.round() - b) * unit;
        if off.abs() < 0.25 * unit {
            self.other.1 = 0;
            g.beat += 0.3 * off;
        } else {
            self.other.1 += 1;
            if self.other.1 >= 2 {
                self.other.1 = 0;
                g.beat += off;
            }
            return;
        }
        // the one of the bar, where the sound has it (at ×2 / ÷2 its bars are others)
        let Some(in_bar) = e.in_bar.filter(|_| self.factor == 1.0 && !self.one_by_hand) else { return };
        let by = (in_bar - g.beat(now - e.ago).round() as i64).rem_euclid(4);
        if by == 0 {
            self.other_one = 0;
            return;
        }
        self.other_one += 1;
        if self.other_one >= 3 {
            self.other_one = 0;
            g.beat += if by == 3 { -1.0 } else { by as f64 };
        }
    }

    pub fn set(&mut self, now: f64, bpm: f64) {
        self.auto = false;
        match &mut self.grid {
            Some(g) => g.tempo(now, bpm),
            None => self.grid = Some(Grid { bpm: bpm.clamp(20.0, 400.0), at: now, beat: 0.0 }),
        }
    }

    pub fn tap(&mut self, now: f64) {
        if self.taps.last().is_some_and(|t| now - t > 2.5) {
            self.taps.clear();
        }
        self.taps.push(now);
        if self.taps.len() > 8 {
            self.taps.remove(0);
        }
        let n = self.taps.len();
        // a stray tap or two must not turn the sound's tempo off
        let enough = if self.auto && self.grid.is_some() { 4 } else { 2 };
        if n >= enough && now > self.taps[0] {
            self.set(now, 60.0 * (n - 1) as f64 / (now - self.taps[0]));
            let g = self.grid.as_mut().unwrap();
            g.beat = g.beat.round();
        }
    }

    /// Now is the one.
    pub fn resync(&mut self, now: f64) {
        if let Some(g) = &mut self.grid {
            self.one_by_hand = true;
            g.beat = (g.beat(now) / BEATS_TO_THE_ONE).round() * BEATS_TO_THE_ONE;
            g.at = now;
        }
    }

    pub fn scale(&mut self, now: f64, by: f64) {
        let Some(g) = &mut self.grid else { return };
        if !(20.0..=400.0).contains(&(g.bpm * by)) {
            return;
        }
        g.tempo(now, g.bpm * by);
        g.beat *= by;
        if self.auto {
            self.factor *= by;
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
    fn finds_the_tempo_and_the_beat() {
        let net = Net::new().unwrap();
        for (bpm, rate) in [(90.0, 48000.0), (120.0, 44100.0), (128.0, 48000.0), (140.0, 48000.0), (174.0, 48000.0)] {
            let secs = 10.3;
            let e = net.estimate(&music(bpm, secs, rate), rate, None).unwrap();
            let found = if (e.bpm * 2.0 - bpm).abs() < 2.0 { e.bpm * 2.0 } else { e.bpm };
            assert!((found - bpm).abs() < 0.5, "{} found as {:?}", bpm, e);
            assert!(e.confidence > 0.3, "{}: {:?}", bpm, e);
            // the last kick
            let off = ((secs - e.ago) * bpm / 60.0 + 0.5).rem_euclid(1.0) - 0.5;
            assert!((off * 60.0 / bpm).abs() < 0.03, "{}: {:.0} ms beside the beat", bpm, off * 60000.0 / bpm);
        }
    }

    /// What it makes of a recording, as it would live: LATERNA_AUDIO=<48 kHz mono f32 raw file> cargo test recording -- --ignored
    /// --nocapture. (ffmpeg -i x.ogg -ac 1 -ar 48000 -f f32le x.raw)
    #[test]
    #[ignore]
    fn recording() {
        let bytes = std::fs::read(std::env::var("LATERNA_AUDIO").expect("LATERNA_AUDIO")).unwrap();
        let x: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        let (net, mut tempo) = (Net::new().unwrap(), Tempo::default());
        for secs in 1..=x.len() / 48000 {
            let e = net.estimate(&x[(secs * 48000).saturating_sub((MEMORY * 48000.0) as usize)..secs * 48000], 48000.0, tempo.known());
            tempo.heard(e, secs as f64);
            if secs % 2 == 0 {
                let heard = e.map_or("-".into(), |e| format!("{:6.1} ({:.2}, {})", e.bpm, e.confidence, e.in_bar.map_or("?".into(), |b| b.to_string())));
                let g = tempo.grid.as_ref().map_or("-".into(), |g| format!("{:6.1} beat {:.2}", g.bpm, g.beat(secs as f64)));
                println!("{:5.1} s  heard {}  shown {}", secs as f64, heard, g);
            }
        }
    }

    #[test]
    fn noise_and_silence_have_no_tempo() {
        let mut d = Detector::new(48000.0);
        d.push(&vec![0.0; 48000 * 9], 0.01, 0.2);
        assert!(d.levels.iter().all(|l| *l < 0.01));
        let net = Net::new().unwrap();
        assert_eq!(net.estimate(&vec![0.0; 48000 * 9], 48000.0, None), None);
        let e = net.estimate(&(0..48000 * 9).map(|i| 0.2 * noise(i)).collect::<Vec<_>>(), 48000.0, None);
        assert!(e.is_none_or(|e| e.confidence <= CLEAR), "{:?}", e);
    }

    /// Two stray taps leave the sound's tempo alone; four set it.
    #[test]
    fn stray_taps() {
        let mut t = Tempo::default();
        t.heard(Some(Estimate { bpm: 128.0, ago: 0.0, confidence: 0.8, in_bar: None }), 10.0);
        t.tap(11.0);
        t.tap(12.2);
        assert!(t.auto && (t.grid.as_ref().unwrap().bpm - 128.0).abs() < 0.1);
        t.tap(13.4);
        t.tap(14.6);
        assert!(!t.auto && (t.grid.as_ref().unwrap().bpm - 50.0).abs() < 0.1);
    }

    /// The kicks of a bar are the bass's hits, one each; steady noise has (almost) none.
    #[test]
    fn hits_are_the_kicks() {
        let mut d = Detector::new(48000.0);
        d.push(&music(120.0, 10.0, 48000.0), 0.01, 0.25);
        assert!((18..=21).contains(&d.hits[0]), "{:?}", d.hits);
        let mut d = Detector::new(48000.0);
        d.push(&(0..480_000).map(noise).collect::<Vec<_>>(), 0.01, 0.25);
        assert!(d.hits[3] <= 2, "{:?}", d.hits);
    }

    #[test]
    fn levels_follow_their_band() {
        let mut d = Detector::new(48000.0);
        let tone = |hz: f32, a: f32| (0..24000).map(|i| a * (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin()).collect::<Vec<_>>();
        d.push(&tone(80.0, 0.5), 0.01, 0.1);
        assert!(d.levels[0] > 0.9 && d.levels[2] < 0.5, "{:?}", d.levels);
        d.push(&tone(5000.0, 0.5), 0.01, 0.1);
        assert!(d.levels[2] > 0.9 && d.levels[0] < 0.1, "{:?}", d.levels);
    }

    #[test]
    fn the_tempo_is_followed_and_corrected() {
        let mut t = Tempo::default();
        let heard = |t: &mut Tempo, bpm: f64, now: f64| {
            let b = now * bpm / 60.0;
            t.heard(Some(Estimate { bpm, ago: b.fract() * 60.0 / bpm, confidence: 1.0, in_bar: None }), now);
        };
        heard(&mut t, 120.0, 10.1);
        assert!((t.grid.unwrap().beat(10.5)).fract().abs() < 1e-6, "10.5 s is a beat");
        // one odd estimate does nothing, a new tempo is taken over
        heard(&mut t, 90.0, 10.6);
        assert_eq!(t.grid.unwrap().bpm, 120.0);
        for k in 0..12 {
            heard(&mut t, 90.0, 11.1 + k as f64 * 0.5);
        }
        let g = t.grid.unwrap();
        assert!((g.bpm - 90.0).abs() < 1e-6);
        let off = (g.beat(20.0) + 0.5).rem_euclid(1.0) - 0.5;
        assert!(off.abs() < 0.02, "20 s is a beat at 90: {}", off);
        // ×2 stays with what is heard
        t.scale(20.0, 2.0);
        heard(&mut t, 90.0, 20.5);
        assert!((t.grid.unwrap().bpm - 180.0).abs() < 1e-6);
        t.resync(21.3);
        assert_eq!(t.grid.unwrap().beat(21.3) % 16.0, 0.0);
        // TAP turns the detection off
        for k in 0..5 {
            t.tap(30.0 + k as f64 * 0.6);
        }
        assert!((t.grid.unwrap().bpm - 100.0).abs() < 1e-6 && !t.auto);
        assert!(t.grid.unwrap().beat(32.4).fract().abs() < 1e-9);
        heard(&mut t, 90.0, 33.0);
        assert!((t.grid.unwrap().bpm - 100.0).abs() < 1e-6);
    }
}
