//! Beat and sound for the patches' values. One input for the whole show (device + channels, chosen on the control page;
//! patches that listen themselves get it too), one tempo, one attack and release.
//!
//! - **Tempo**: found in the sound (`Detector`: how much the spectrum grows, 100 times a second; the period that
//!   repeats best over the last 8 s), or by TAP, which turns the detection off until "auto". ×2 / ÷2 and RESYNC (now is
//!   the one) correct either. Without a clear beat the last tempo goes on.
//! - **Levels**: bass, mid, high and all, 0..1 of the loudest of the last seconds, smoothed by attack and release.
//! - **`Anim`**: what a value follows: a curve over some beats, or a level, between two ends. Each running patch works
//!   out its values at its own frames, from the beat position (`Beat::now`).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cables_core::audio;
use rustfft::{num_complex::Complex, Fft, FftPlanner};
use serde_json::{json, Value};

const WINDOW: usize = 1024;
/// seconds of sound the tempo is looked for in
const MEMORY: f64 = 8.0;
/// bass, mid, high, all: Hz
const BANDS: [(f32, f32); 4] = [(30.0, 150.0), (150.0, 2000.0), (2000.0, 12000.0), (30.0, 12000.0)];
/// a sound quieter than this is not turned up
const QUIET: f32 = 0.002;
const BEATS_TO_THE_ONE: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub bpm: f64,
    /// the last beat was so many seconds before the newest sample
    pub ago: f64,
    /// 0..1
    pub confidence: f64,
}

pub struct Detector {
    rate: f64,
    hop: usize,
    hann: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
    buf: VecDeque<f32>,
    /// samples since the last analysis
    fresh: usize,
    before: Vec<f32>,
    /// how much the spectrum grew, per hop
    onsets: VecDeque<f32>,
    loudest: [f32; 4],
    levels: [f32; 4],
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
            before: vec![0.0; WINDOW / 2],
            onsets: VecDeque::new(),
            loudest: [QUIET; 4],
            levels: [0.0; 4],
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
            let t = if l > self.levels[k] { attack } else { release };
            self.levels[k] += (l - self.levels[k]) * (1.0 - (-dt / t.max(1e-4)).exp()) as f32;
        }
        // per band, the bass counting most: the beat is the kick, not the hats between
        let mut grown = 0.0;
        for ((from, to), weight) in BANDS.iter().zip([1.0, 0.35, 0.15]) {
            let (a, z) = (bin(*from), bin(*to).max(bin(*from) + 1));
            let mut sum = 0.0;
            for (m, b) in mags[a..z].iter().zip(&mut self.before[a..z]) {
                let l = (1.0 + 200.0 * m).ln();
                sum += (l - *b).max(0.0);
                *b = l;
            }
            grown += weight * sum / (z - a) as f32;
        }
        self.onsets.push_back(grown);
        while self.onsets.len() as f64 > MEMORY * self.per_second() {
            self.onsets.pop_front();
        }
    }

    /// The tempo of the last seconds (None: too little sound so far, or silence).
    pub fn estimate(&self) -> Option<Estimate> {
        let fps = self.per_second();
        let n = self.onsets.len();
        if (n as f64) < 4.0 * fps {
            return None;
        }
        // what stands out of its surroundings, a little blurred (a beat is not exactly on a hop)
        let raw: Vec<f32> = self.onsets.iter().copied().collect();
        let r = (0.2 * fps) as usize;
        let peaks: Vec<f32> = (0..n)
            .map(|i| {
                let around = &raw[i.saturating_sub(r)..(i + r + 1).min(n)];
                (raw[i] - around.iter().sum::<f32>() / around.len() as f32).max(0.0)
            })
            .collect();
        let x: Vec<f32> = (0..n).map(|i| 0.25 * peaks[i.saturating_sub(1)] + 0.5 * peaks[i] + 0.25 * peaks[(i + 1).min(n - 1)]).collect();
        let mean = x.iter().sum::<f32>() / n as f32;
        if mean < 1e-2 {
            return None;
        }
        let repeats = |lag: usize| if lag >= n { 0.0 } else { x[lag..].iter().zip(&x).map(|(a, b)| a * b).sum::<f32>() / (n - lag) as f32 };
        let of = |bpm: f64| 60.0 * fps / bpm;
        let lag = (of(190.0) as usize..=of(60.0) as usize)
            .map(|l| {
                let s = repeats(l) + 0.5 * repeats(2 * l) + 0.25 * repeats(4 * l);
                // of two that fit (half, double), the one nearer to 120
                let far = (60.0 * fps / l as f64 / 120.0).log2() / 0.8;
                (l, s as f64 * (-0.5 * far * far).exp())
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))?
            .0 as f64;
        // exactly: the beats, counted back from now, that meet the most
        let at = |t: f64| {
            let i = t.floor();
            let f = (t - i) as f32;
            x[i as usize] * (1.0 - f) + x.get(i as usize + 1).copied().unwrap_or(0.0) * f
        };
        let mut best = (0.0f64, lag, 0.0);
        for k in -40..=40 {
            let p = lag * (1.0 + k as f64 * 0.001);
            let mut ago = 0.0;
            while ago < p {
                let (mut sum, mut w, mut all, mut t) = (0.0, 1.0, 0.0, (n - 1) as f64 - ago);
                while t >= 0.0 {
                    sum += w * at(t) as f64;
                    all += w;
                    w *= 0.97;
                    t -= p;
                }
                if sum / all > best.0 {
                    best = (sum / all, p, ago);
                }
                ago += 0.5;
            }
        }
        Some(Estimate { bpm: 60.0 * fps / best.1, ago: best.2 / fps, confidence: ((best.0 / mean as f64 - 2.0) / 3.0).clamp(0.0, 1.0) })
    }
}

/// The beat position: `beat` at time `at` (s), going on at `bpm`.
#[derive(Clone, Copy, Debug)]
struct Grid {
    bpm: f64,
    at: f64,
    beat: f64,
}

impl Grid {
    fn beat(&self, t: f64) -> f64 {
        self.beat + (t - self.at) * self.bpm / 60.0
    }
    /// Another tempo from `t` on, at the same position.
    fn tempo(&mut self, t: f64, bpm: f64) {
        self.beat = self.beat(t);
        self.at = t;
        self.bpm = bpm.clamp(20.0, 400.0);
    }
}

struct Tempo {
    grid: Option<Grid>,
    /// the sound sets it (not TAP or a typed tempo)
    auto: bool,
    /// ×2 / ÷2 on what is detected
    factor: f64,
    confidence: f64,
    taps: Vec<f64>,
    /// estimates in a row that tell another tempo / another phase
    other: (u32, u32),
}

impl Default for Tempo {
    fn default() -> Tempo {
        Tempo { grid: None, auto: true, factor: 1.0, confidence: 0.0, taps: vec![], other: (0, 0) }
    }
}

impl Tempo {
    fn heard(&mut self, e: Option<Estimate>, now: f64) {
        self.confidence = e.map_or(0.0, |e| e.confidence);
        let Some(e) = e.filter(|e| self.auto && e.confidence > 0.15) else { return };
        let bpm = e.bpm * self.factor;
        let Some(g) = &mut self.grid else {
            self.grid = Some(Grid { bpm, at: now - e.ago, beat: 0.0 });
            return;
        };
        // at ÷2 every second beat heard is a half one
        let unit = self.factor.min(1.0);
        if (bpm / g.bpm - 1.0).abs() > 0.04 {
            self.other.0 += 1;
            if self.other.0 < 3 {
                return;
            }
            g.tempo(now, bpm);
            self.other = (0, u32::MAX - 1);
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
            if self.other.1 >= 4 {
                self.other.1 = 0;
                g.beat += off;
            }
        }
    }

    fn set(&mut self, now: f64, bpm: f64) {
        self.auto = false;
        match &mut self.grid {
            Some(g) => g.tempo(now, bpm),
            None => self.grid = Some(Grid { bpm: bpm.clamp(20.0, 400.0), at: now, beat: 0.0 }),
        }
    }

    fn tap(&mut self, now: f64) {
        if self.taps.last().is_some_and(|t| now - t > 2.5) {
            self.taps.clear();
        }
        self.taps.push(now);
        if self.taps.len() > 8 {
            self.taps.remove(0);
        }
        let n = self.taps.len();
        if n >= 2 && now > self.taps[0] {
            self.set(now, 60.0 * (n - 1) as f64 / (now - self.taps[0]));
            let g = self.grid.as_mut().unwrap();
            g.beat = g.beat.round();
        }
    }

    /// Now is the one.
    fn resync(&mut self, now: f64) {
        if let Some(g) = &mut self.grid {
            g.beat = (g.beat(now) / BEATS_TO_THE_ONE).round() * BEATS_TO_THE_ONE;
            g.at = now;
        }
    }

    fn scale(&mut self, now: f64, by: f64) {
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

/// Chosen on the page, kept in the layout ("beat").
#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    /// a device's name ("": none)
    pub input: String,
    /// "1", "1,2", "3-4" ("": all)
    pub channels: String,
    /// seconds
    pub attack: f64,
    pub release: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { input: String::new(), channels: String::new(), attack: 0.01, release: 0.25 }
    }
}

impl Settings {
    /// `self` with what `v` says.
    pub fn with(&self, v: &Value) -> Settings {
        let text = |k: &str, old: &str| v[k].as_str().unwrap_or(old).to_string();
        let secs = |k: &str, old: f64| v[k].as_f64().filter(|s| s.is_finite()).map_or(old, |s| s.clamp(0.001, 5.0));
        let channels = Some(text("channels", &self.channels)).filter(|c| c.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '-')).unwrap_or_default();
        Settings { input: text("input", &self.input), channels, attack: secs("attack", self.attack), release: secs("release", self.release) }
    }
    pub fn to_json(&self) -> Value {
        json!({"input": self.input, "channels": self.channels, "attack": self.attack, "release": self.release})
    }
    /// For audio::select.
    fn spec(&self) -> Option<String> {
        match (self.input.as_str(), self.channels.as_str()) {
            ("", _) => None,
            (d, "") => Some(d.to_string()),
            (d, c) => Some(format!("{}:{}", d, c)),
        }
    }
}

struct State {
    settings: Settings,
    tempo: Tempo,
    levels: [f32; 4],
    /// the inputs of this computer: name, channels
    devices: Vec<(String, u16)>,
    look: bool,
    error: Option<String>,
}

/// The show's beat and sound.
pub struct Beat {
    epoch: Instant,
    state: Mutex<State>,
}

/// The beat and the sound at one moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now {
    /// None: no tempo yet (curves stand still)
    pub beat: Option<f64>,
    pub bpm: f64,
    pub levels: [f32; 4],
    pub attack: f64,
    pub release: f64,
}

impl Beat {
    pub fn new(settings: Settings) -> Beat {
        Beat { epoch: Instant::now(), state: Mutex::new(State { settings, tempo: Tempo::default(), levels: [0.0; 4], devices: vec![], look: true, error: None }) }
    }

    /// Seconds, as `now` takes them.
    pub fn time(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    pub fn now(&self, t: f64) -> Now {
        let s = self.state.lock().unwrap();
        Now { beat: s.tempo.grid.map(|g| g.beat(t)), bpm: s.tempo.grid.map_or(0.0, |g| g.bpm), levels: s.levels, attack: s.settings.attack, release: s.settings.release }
    }

    pub fn tap(&self) {
        let t = self.time();
        self.state.lock().unwrap().tempo.tap(t);
    }

    /// There is something to show.
    pub fn on(&self) -> bool {
        let s = self.state.lock().unwrap();
        s.tempo.grid.is_some() || !s.settings.input.is_empty()
    }

    /// {"tap": true} | {"resync": true} | {"scale": 2 | 0.5} | {"bpm": 128} | {"auto": bool} | {"look": true} (for
    /// devices), or settings {input, channels, attack, release}: these are returned, to be kept.
    pub fn message(&self, v: &Value) -> Option<Settings> {
        let now = self.time();
        let mut s = self.state.lock().unwrap();
        let yes = |k: &str| v[k] == true;
        if yes("tap") {
            s.tempo.tap(now);
        } else if yes("resync") {
            s.tempo.resync(now);
        } else if let Some(by) = v["scale"].as_f64().filter(|by| *by == 2.0 || *by == 0.5) {
            s.tempo.scale(now, by);
        } else if let Some(bpm) = v["bpm"].as_f64().filter(|b| *b > 0.0) {
            s.tempo.set(now, bpm);
        } else if let Some(on) = v["auto"].as_bool() {
            s.tempo.auto = on;
            s.tempo.factor = 1.0;
        } else if yes("look") {
            s.look = true;
        } else {
            s.settings = s.settings.with(v);
            return Some(s.settings.clone());
        }
        None
    }

    pub fn to_json(&self) -> Value {
        let t = self.time();
        let s = self.state.lock().unwrap();
        let mut v = s.settings.to_json();
        v["bpm"] = json!(s.tempo.grid.map(|g| g.bpm));
        v["beat"] = json!(s.tempo.grid.map(|g| g.beat(t)));
        v["auto"] = json!(s.tempo.auto);
        v["confidence"] = json!(s.tempo.confidence);
        v["levels"] = json!(s.levels);
        v["devices"] = s.devices.iter().map(|(n, c)| json!({"name": n, "channels": c})).collect();
        v["error"] = json!(s.error);
        v
    }
}

/// Listens until dropped.
pub struct Listener {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take().filter(|t| t.is_finished()) {
            let _ = t.join();
        }
    }
}

pub fn listen(beat: Arc<Beat>) -> Listener {
    let stop = Arc::new(AtomicBool::new(false));
    let st = stop.clone();
    let thread = std::thread::Builder::new().name("beat".into()).spawn(move || run(&beat, &st)).ok();
    Listener { stop, thread }
}

fn run(beat: &Beat, stop: &AtomicBool) {
    let mut open: Option<String> = None;
    let mut input: Option<Arc<audio::AudioIn>> = None;
    let mut again = Instant::now();
    let mut detector = Detector::new(48000.0);
    let (mut heard, mut asked) = (0, Instant::now());
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(5));
        let (settings, look) = {
            let mut s = beat.state.lock().unwrap();
            (s.settings.clone(), std::mem::take(&mut s.look))
        };
        if look {
            let d = audio::devices();
            beat.state.lock().unwrap().devices = d;
        }
        let want = settings.spec();
        if want != open || (want.is_some() && input.is_none() && Instant::now() >= again) {
            let r = audio::select(want.as_deref());
            let mut s = beat.state.lock().unwrap();
            s.error = r.as_ref().err().cloned();
            s.levels = [0.0; 4];
            drop(s);
            input = r.ok().flatten();
            open = want;
            again = Instant::now() + Duration::from_secs(3);
            detector = Detector::new(input.as_ref().map_or(48000.0, |i| i.sample_rate()));
            heard = input.as_ref().map_or(0, |i| i.delivered());
        }
        let Some(i) = &input else { continue };
        if i.sample_rate() != detector.rate {
            detector = Detector::new(i.sample_rate());
        }
        let samples = i.since(&mut heard);
        detector.push(&samples, settings.attack, settings.release);
        let e = (asked.elapsed() >= Duration::from_millis(500)).then(|| {
            asked = Instant::now();
            detector.estimate()
        });
        let now = beat.time();
        let mut s = beat.state.lock().unwrap();
        s.levels = detector.levels;
        if let Some(e) = e {
            s.tempo.heard(e, now);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Sine,
    Triangle,
    Square,
    Up,
    Down,
    /// up within the attack, down with the release
    Hit,
    /// another value each time
    Random,
    /// another curve each time
    RandomCurve,
}

const CURVES: [(&str, Curve); 8] = [
    ("sine", Curve::Sine),
    ("triangle", Curve::Triangle),
    ("square", Curve::Square),
    ("up", Curve::Up),
    ("down", Curve::Down),
    ("hit", Curve::Hit),
    ("random", Curve::Random),
    ("randomCurve", Curve::RandomCurve),
];
const LEVELS: [&str; 4] = ["bass", "mid", "high", "all"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follow {
    Beat { curve: Curve, beats: f64 },
    Level(usize),
}

/// What a value follows, between `from` and `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anim {
    pub follow: Follow,
    pub from: f64,
    pub to: f64,
}

impl Anim {
    /// {"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1} | {"mode": "audio", "band": "bass", …}
    pub fn parse(v: &Value) -> Option<Anim> {
        let num = |k: &str| v[k].as_f64().filter(|n| n.is_finite());
        let follow = match v["mode"].as_str()? {
            "beat" => Follow::Beat { curve: CURVES.iter().find(|(n, _)| v["curve"] == *n)?.1, beats: num("beats").filter(|b| (0.05..=256.0).contains(b))? },
            "audio" => Follow::Level(LEVELS.iter().position(|n| v["band"] == *n)?),
            _ => return None,
        };
        Some(Anim { follow, from: num("from")?, to: num("to")? })
    }

    /// `name`: the value's own; two that are random do not go together.
    pub fn value(&self, name: &str, now: &Now) -> f64 {
        let k = match self.follow {
            Follow::Level(b) => now.levels[b] as f64,
            Follow::Beat { curve, beats } => match now.beat {
                Some(b) => {
                    let n = (b / beats).floor();
                    along(curve, b / beats - n, n as i64, beats * 60.0 / now.bpm.max(1.0), name, now)
                }
                None => 0.0,
            },
        };
        self.from + (self.to - self.from) * k
    }
}

/// `curve` at `p` (0..1) of its `n`-th time, which takes `secs`: 0..1.
fn along(curve: Curve, p: f64, n: i64, secs: f64, name: &str, now: &Now) -> f64 {
    match curve {
        Curve::Sine => 0.5 - 0.5 * (std::f64::consts::TAU * p).cos(),
        Curve::Triangle => 1.0 - (2.0 * p - 1.0).abs(),
        Curve::Square => (p < 0.5) as u8 as f64,
        Curve::Up => p,
        Curve::Down => 1.0 - p,
        Curve::Hit => {
            let t = p * secs;
            if t < now.attack { t / now.attack } else { (-(t - now.attack) / now.release).exp() }
        }
        Curve::Random => {
            let (a, b) = (chance(name, n - 1), chance(name, n));
            a + (b - a) * (p * secs / now.attack).min(1.0)
        }
        Curve::RandomCurve => {
            let one = CURVES[(chance(name, n) * 6.0) as usize].1;
            along(one, p, n, secs, name, now)
        }
    }
}

/// The `n`-th random number (0..1) of `name`: the same in every copy of a patch.
fn chance(name: &str, n: i64) -> f64 {
    let mut h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise 0..1, the same each run.
    fn noise(i: usize) -> f32 {
        chance("noise", i as i64) as f32 * 2.0 - 1.0
    }

    /// Kicks on the beat, hats between them, a chord and noise underneath.
    fn music(bpm: f64, secs: f64, rate: f64) -> Vec<f32> {
        (0..(secs * rate) as usize)
            .map(|i| {
                let t = i as f64 / rate;
                let beat = t * bpm / 60.0;
                let since = beat.fract() * 60.0 / bpm;
                let off = (beat + 0.5).fract() * 60.0 / bpm;
                let kick = (std::f64::consts::TAU * (50.0 * since + 4.0 * (1.0 - (-since * 30.0).exp()))).sin() * (-since * 12.0).exp();
                let hat = noise(i) as f64 * (-off * 60.0).exp();
                let chord = [220.0, 277.0, 330.0].iter().map(|f| (std::f64::consts::TAU * f * t).sin()).sum::<f64>();
                (0.5 * kick + 0.12 * hat + 0.05 * chord) as f32 + 0.01 * noise(i + 7)
            })
            .collect()
    }

    #[test]
    fn finds_the_tempo_and_the_beat() {
        for (bpm, rate) in [(90.0, 48000.0), (120.0, 44100.0), (128.0, 48000.0), (140.0, 48000.0), (174.0, 48000.0)] {
            let mut d = Detector::new(rate);
            let secs = 10.3;
            d.push(&music(bpm, secs, rate), 0.01, 0.2);
            let e = d.estimate().unwrap();
            let found = if (e.bpm * 2.0 - bpm).abs() < 2.0 { e.bpm * 2.0 } else { e.bpm };
            assert!((found - bpm).abs() < 0.5, "{} found as {:?}", bpm, e);
            assert!(e.confidence > 0.3, "{}: {:?}", bpm, e);
            // the last kick
            let off = ((secs - e.ago) * bpm / 60.0 + 0.5).rem_euclid(1.0) - 0.5;
            assert!((off * 60.0 / bpm).abs() < 0.03, "{}: {:.0} ms beside the beat", bpm, off * 60000.0 / bpm);
        }
    }

    #[test]
    fn noise_and_silence_have_no_tempo() {
        let mut d = Detector::new(48000.0);
        d.push(&vec![0.0; 48000 * 9], 0.01, 0.2);
        assert_eq!(d.estimate(), None);
        assert!(d.levels.iter().all(|l| *l < 0.01));
        let mut d = Detector::new(48000.0);
        d.push(&(0..48000 * 9).map(|i| 0.2 * noise(i)).collect::<Vec<_>>(), 0.01, 0.2);
        assert!(d.estimate().is_none_or(|e| e.confidence <= 0.15), "{:?}", d.estimate());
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
            t.heard(Some(Estimate { bpm, ago: b.fract() * 60.0 / bpm, confidence: 1.0 }), now);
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

    #[test]
    fn values_follow() {
        let now = |beat: f64| Now { beat: Some(beat), bpm: 120.0, levels: [0.5, 0.0, 0.0, 1.0], attack: 0.1, release: 0.2 };
        let a = |v: Value| Anim::parse(&v).unwrap();
        let beat = |curve: &str, beats: f64| a(json!({"mode": "beat", "curve": curve, "beats": beats, "from": 10, "to": 20}));
        assert_eq!(a(json!({"mode": "audio", "band": "bass", "from": 2, "to": 0})).value("x", &now(0.0)), 1.0, "also downwards");
        assert!((beat("sine", 4.0).value("x", &now(2.0)) - 20.0).abs() < 1e-9);
        assert_eq!(beat("up", 4.0).value("x", &now(5.0)), 12.5);
        assert_eq!((beat("square", 1.0).value("x", &now(3.2)), beat("square", 1.0).value("x", &now(3.7))), (20.0, 10.0));
        assert!((beat("hit", 1.0).value("x", &now(8.2)) - 20.0).abs() < 1e-6, "0.1 s after the beat: the attack is over");
        assert!(beat("hit", 1.0).value("x", &now(8.9)) < 13.0);
        assert_eq!(beat("sine", 4.0).value("x", &Now::default()), 10.0, "no tempo yet");
        // random: within the range, stays during its time, differs between times and names
        let r = beat("random", 1.0);
        let v: Vec<f64> = (0..50).map(|k| r.value("x", &now(k as f64 + 0.5))).collect();
        assert!(v.iter().all(|v| (10.0..=20.0).contains(v)) && v.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(r.value("x", &now(3.5)), r.value("x", &now(3.9)));
        assert_ne!(r.value("x", &now(3.5)), r.value("y", &now(3.5)));
        let m = beat("randomCurve", 1.0);
        let at: std::collections::BTreeSet<i64> = (0..60).map(|k| (m.value("x", &now(k as f64 + 0.3)) * 1000.0) as i64).collect();
        assert!(at.len() >= 4, "several curves: {:?}", at);
        assert_eq!(Anim::parse(&json!({"mode": "beat", "curve": "nope", "beats": 1, "from": 0, "to": 1})), None);
        assert_eq!(Anim::parse(&json!(null)), None);
    }

    #[test]
    fn settings_are_cleaned() {
        let s = Settings::default().with(&json!({"input": "Mic", "channels": "1-2", "attack": 99}));
        assert_eq!((s.spec().as_deref(), s.attack, s.release), (Some("Mic:1-2"), 5.0, 0.25));
        assert_eq!(s.with(&json!({"channels": "x;"})).channels, "");
        assert_eq!(Settings::default().with(&s.to_json()), s);
        assert_eq!(Settings::default().spec(), None);
    }
}
