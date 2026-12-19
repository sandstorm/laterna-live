//! Tempo and bar from sound. No device, no thread of its own, no clock: every time is an argument.
//!
//! - **`Net`**: the tempo and the beat in the last seconds of sound (`MEMORY`), by the small "Beat This!" network
//!   (models/README.md): an `Estimate`.
//! - **`Tempo`**: the beat that goes on (`Grid`: its position at a time), from estimates (`heard`), TAP, a typed tempo,
//!   ×2 / ÷2 and RESYNC (now is the one). Without a clear beat the last tempo goes on.

mod net;
pub use net::Net;

/// seconds of sound the tempo is looked for in
pub const MEMORY: f64 = 12.0;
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

pub struct Tempo {
    grid: Option<Grid>,
    /// the sound sets it (not TAP or a typed tempo)
    auto: bool,
    /// ×2 / ÷2 on what is detected
    factor: f64,
    confidence: f64,
    taps: Vec<f64>,
    /// estimates in a row that tell another tempo / another phase
    other: (u32, u32),
    /// that other tempo
    other_bpm: f64,
    /// estimates in a row that have the one elsewhere
    other_one: u32,
    /// the one was set by hand (`resync`): it stays there
    one_by_hand: bool,
}

impl Default for Tempo {
    fn default() -> Tempo {
        Tempo { grid: None, auto: true, factor: 1.0, confidence: 0.0, taps: vec![], other: (0, 0), other_bpm: 0.0, other_one: 0, one_by_hand: false }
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
        self.grid.as_ref().filter(|_| self.auto).map(|g| g.bpm / self.factor)
    }

    /// The sound sets the tempo (on), or TAP and typed tempos do; either way without ×2 / ÷2.
    pub fn set_auto(&mut self, on: bool) {
        self.auto = on;
        self.factor = 1.0;
    }

    pub fn heard(&mut self, e: Option<Estimate>, now: f64) {
        self.confidence = e.map_or(0.0, |e| e.confidence);
        let Some(e) = e.filter(|e| self.auto && e.confidence > CLEAR) else { return };
        let bpm = e.bpm * self.factor;
        let Some(g) = self.grid else {
            if e.confidence > SURE {
                self.grid = Some(Grid::new(bpm, now - e.ago, e.in_bar.unwrap_or(0) as f64));
                self.one_by_hand = false;
            }
            return;
        };
        self.grid = Some(self.follow(g, e, bpm, now));
    }

    /// `g` after the estimate `e` (its tempo × the factor: `bpm`).
    fn follow(&mut self, g: Grid, e: Estimate, bpm: f64, now: f64) -> Grid {
        // at ÷2 every second beat heard is a half one
        let unit = self.factor.min(1.0);
        let g = if (bpm / g.bpm - 1.0).abs() > 0.04 {
            // another one only when it is heard for some seconds, always the same
            let again = (bpm / self.other_bpm - 1.0).abs() < 0.03;
            self.other.0 = if again { self.other.0 + 1 } else { 1 };
            self.other_bpm = bpm;
            if self.other.0 < 4 || e.confidence < SURE {
                return g;
            }
            self.other = (0, u32::MAX - 1);
            (self.other_one, self.one_by_hand) = (u32::MAX - 1, false);
            g.with_tempo(now, bpm)
        } else {
            self.other.0 = 0;
            g.with_tempo(now, g.bpm + 0.3 * (bpm - g.bpm))
        };
        let b = g.beat(now - e.ago) / unit;
        let off = (b.round() - b) * unit;
        let g = if off.abs() < 0.25 * unit {
            self.other.1 = 0;
            g.nudged(0.3 * off)
        } else {
            self.other.1 += 1;
            if self.other.1 >= 2 {
                self.other.1 = 0;
                return g.nudged(off);
            }
            return g;
        };
        // the one of the bar, where the sound has it (at ×2 / ÷2 its bars are others)
        let Some(in_bar) = e.in_bar.filter(|_| self.factor == 1.0 && !self.one_by_hand) else { return g };
        let by = (in_bar - g.beat(now - e.ago).round() as i64).rem_euclid(4);
        if by == 0 {
            self.other_one = 0;
            return g;
        }
        self.other_one += 1;
        if self.other_one < 3 {
            return g;
        }
        self.other_one = 0;
        g.nudged(if by == 3 { -1.0 } else { by as f64 })
    }

    pub fn set(&mut self, now: f64, bpm: f64) {
        self.auto = false;
        self.grid = Some(match self.grid {
            Some(g) => g.with_tempo(now, bpm),
            None => Grid::new(bpm.clamp(20.0, 400.0), now, 0.0),
        });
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
            self.grid = self.grid.map(|g| g.with_beat_at(now, g.beat(now).round()));
        }
    }

    /// Now is the one.
    pub fn resync(&mut self, now: f64) {
        if let Some(g) = self.grid {
            self.one_by_hand = true;
            self.grid = Some(g.with_beat_at(now, (g.beat(now) / BEATS_TO_THE_ONE).round() * BEATS_TO_THE_ONE));
        }
    }

    pub fn scale(&mut self, now: f64, by: f64) {
        let Some(g) = self.grid else { return };
        if !(20.0..=400.0).contains(&(g.bpm * by)) {
            return;
        }
        let g = g.with_tempo(now, g.bpm * by);
        self.grid = Some(g.with_beat_at(now, g.beat(now) * by));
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
                let g = tempo.grid().map_or("-".into(), |g| format!("{:6.1} beat {:.2}", g.bpm(), g.beat(secs as f64)));
                println!("{:5.1} s  heard {}  shown {}", secs as f64, heard, g);
            }
        }
    }

    #[test]
    fn noise_and_silence_have_no_tempo() {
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
        assert!(t.auto() && (t.grid().unwrap().bpm() - 128.0).abs() < 0.1);
        t.tap(13.4);
        t.tap(14.6);
        assert!(!t.auto() && (t.grid().unwrap().bpm() - 50.0).abs() < 0.1);
    }
    #[test]
    fn the_tempo_is_followed_and_corrected() {
        let mut t = Tempo::default();
        let heard = |t: &mut Tempo, bpm: f64, now: f64| {
            let b = now * bpm / 60.0;
            t.heard(Some(Estimate { bpm, ago: b.fract() * 60.0 / bpm, confidence: 1.0, in_bar: None }), now);
        };
        heard(&mut t, 120.0, 10.1);
        assert!((t.grid().unwrap().beat(10.5)).fract().abs() < 1e-6, "10.5 s is a beat");
        // one odd estimate does nothing, a new tempo is taken over
        heard(&mut t, 90.0, 10.6);
        assert_eq!(t.grid().unwrap().bpm(), 120.0);
        for k in 0..12 {
            heard(&mut t, 90.0, 11.1 + k as f64 * 0.5);
        }
        let g = t.grid().unwrap();
        assert!((g.bpm() - 90.0).abs() < 1e-6);
        let off = (g.beat(20.0) + 0.5).rem_euclid(1.0) - 0.5;
        assert!(off.abs() < 0.02, "20 s is a beat at 90: {}", off);
        // ×2 stays with what is heard
        t.scale(20.0, 2.0);
        heard(&mut t, 90.0, 20.5);
        assert!((t.grid().unwrap().bpm() - 180.0).abs() < 1e-6);
        t.resync(21.3);
        assert_eq!(t.grid().unwrap().beat(21.3) % 16.0, 0.0);
        // TAP turns the detection off
        for k in 0..5 {
            t.tap(30.0 + k as f64 * 0.6);
        }
        assert!((t.grid().unwrap().bpm() - 100.0).abs() < 1e-6 && !t.auto());
        assert!(t.grid().unwrap().beat(32.4).fract().abs() < 1e-9);
        heard(&mut t, 90.0, 33.0);
        assert!((t.grid().unwrap().bpm() - 100.0).abs() < 1e-6);
    }
}
