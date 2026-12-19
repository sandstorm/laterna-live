//! Beat and sound for the patches' values. One input for the whole show (device + channels, chosen on the control page;
//! patches that listen themselves get it too), one tempo, one attack and release.
//!
//! - **Tempo**: found in the last 12 s of sound, once a second (laterna-algo-beat), with the one of the bar, or by TAP, which turns the detection off until "auto". ×2 / ÷2 and RESYNC (now is
//!   the one) correct either. Without a clear beat the last tempo goes on.
//! - **Levels**: bass, mid, high and all, 0..1 of the loudest of the last seconds, smoothed by attack and release.
//! - **`Follow`**: what a value follows: a curve over some beats, or a level, between two ends. Each running patch works
//!   out its values at its own frames, from the beat position (`Beat::now`).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laterna_algo_beat::{Detector, Net, Tempo, MEMORY};
use laterna_base_media::audio;
use serde_json::{json, Value};

/// seconds between two looks for it
const LOOK: f64 = 1.0;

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
    /// per band: how often it hit, and when last (`Beat::time`)
    hits: [(i64, f64); 4],
    /// the inputs of this computer: name, channels
    devices: Vec<(String, u16)>,
    look: bool,
    error: Option<String>,
    /// the input is open and delivers nothing but silence
    silent: bool,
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
    /// per band: how often it hit, and how many seconds ago last
    pub hits: [(i64, f64); 4],
    pub attack: f64,
    pub release: f64,
}

impl Beat {
    pub fn new(settings: Settings) -> Beat {
        Beat { epoch: Instant::now(), state: Mutex::new(State { settings, tempo: Tempo::default(), levels: [0.0; 4], hits: [(0, 0.0); 4], devices: vec![], look: true, error: None, silent: false }) }
    }

    /// Seconds, as `now` takes them.
    pub fn time(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    pub fn now(&self, t: f64) -> Now {
        let s = self.state.lock().unwrap();
        Now { beat: s.tempo.grid.map(|g| g.beat(t)), bpm: s.tempo.grid.map_or(0.0, |g| g.bpm), levels: s.levels, hits: s.hits.map(|(n, at)| (n, (t - at).max(0.0))), attack: s.settings.attack, release: s.settings.release }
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
        v["silent"] = json!(s.silent);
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
    let (tx, rx) = sync_channel(1);
    let b = beat.clone();
    // (it ends with the listener, whose sounds stop coming)
    let _ = std::thread::Builder::new().name("beat finder".into()).spawn(move || find(&b, rx));
    let thread = std::thread::Builder::new().name("beat".into()).spawn(move || run(&beat, &st, tx)).ok();
    Listener { stop, thread }
}

/// Sound to look for the beat in: the samples, their rate, when the newest came.
type Heard = (Vec<f32>, f64, f64);

/// Looks for the beat in what `listen` hands over (a thread of its own: the levels must not wait for it).
fn find(beat: &Beat, sounds: Receiver<Heard>) {
    let net = match Net::new() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("{}", e);
            beat.state.lock().unwrap().error = Some(e);
            return;
        }
    };
    for (sound, rate, at) in sounds {
        let known = beat.state.lock().unwrap().tempo.known();
        let e = net.estimate(&sound, rate, known);
        beat.state.lock().unwrap().tempo.heard(e, at);
    }
}

fn run(beat: &Beat, stop: &AtomicBool, sounds: SyncSender<Heard>) {
    // the last seconds
    let mut memory: VecDeque<f32> = VecDeque::new();
    let mut open: Option<String> = None;
    let mut input: Option<Arc<audio::AudioIn>> = None;
    let mut again = Instant::now();
    let mut detector = Detector::new(48000.0);
    let (mut heard, mut asked) = (0, Instant::now());
    // when there was something to hear
    let mut sound = Instant::now();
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
            s.silent = false;
            drop(s);
            sound = Instant::now();
            input = r.ok().flatten();
            open = want;
            again = Instant::now() + Duration::from_secs(3);
            detector = Detector::new(input.as_ref().map_or(48000.0, |i| i.sample_rate()));
            heard = input.as_ref().map_or(0, |i| i.delivered());
            memory.clear();
        }
        let Some(i) = &input else { continue };
        if i.sample_rate() != detector.rate {
            detector = Detector::new(i.sample_rate());
            memory.clear();
        }
        let samples = i.since(&mut heard);
        let before = detector.hits;
        detector.push(&samples, settings.attack, settings.release);
        if samples.iter().any(|s| s.abs() > 0.001) {
            sound = Instant::now();
        }
        memory.extend(&samples);
        let most = (MEMORY * detector.rate) as usize;
        memory.drain(..memory.len().saturating_sub(most));
        let now = beat.time();
        let mut s = beat.state.lock().unwrap();
        s.levels = detector.levels;
        s.silent = sound.elapsed() > Duration::from_secs(2);
        for (k, h) in s.hits.iter_mut().enumerate().filter(|(k, _)| detector.hits[*k] != before[*k]) {
            *h = (h.0 + detector.hits[k] - before[k], now);
        }
        drop(s);
        if asked.elapsed().as_secs_f64() >= LOOK {
            asked = Instant::now();
            // (still at the last one: the next second)
            let _ = sounds.try_send((memory.iter().copied().collect(), detector.rate, now));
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
    /// another colour each time, whatever the two ends are (only for colours)
    RandomColor,
    /// another curve each time
    RandomCurve,
}

const CURVES: [(&str, Curve); 9] = [
    ("sine", Curve::Sine),
    ("triangle", Curve::Triangle),
    ("square", Curve::Square),
    ("up", Curve::Up),
    ("down", Curve::Down),
    ("hit", Curve::Hit),
    ("random", Curve::Random),
    ("randomCurve", Curve::RandomCurve),
    ("randomColor", Curve::RandomColor),
];
const LEVELS: [&str; 4] = ["bass", "mid", "high", "all"];

/// What a value follows: a curve over some beats, the level of a band, or the hits in one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    Beat { curve: Curve, beats: f64 },
    Level(usize),
    /// another step at each hit in a band: the other end, a random value or colour
    Hits { band: usize, each: Each },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Each {
    Switch,
    Random,
    RandomColor,
}

/// The two ends: numbers, or colours [r, g, b, a].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ends {
    Numbers(f64, f64),
    Colors([f64; 4], [f64; 4]),
}

/// What a value follows, between `from` and `to` (stored as layout.json's `"anims"`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub signal: Signal,
    pub ends: Ends,
    /// what changes in steps (random, at each hit) glides there instead of jumping
    pub soft: bool,
}

impl Follow {
    /// {"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1} | {"mode": "audio", "band": "bass", …}; audio also
    /// with "each": "switch" | "random" | "randomColor" (a step at each hit, else the level); steps with "soft": true glide.
    /// The ends of a colour are [r, g, b, a].
    pub fn parse(v: &Value) -> Option<Follow> {
        let num = |k: &str| v[k].as_f64().filter(|n| n.is_finite());
        let signal = match v["mode"].as_str()? {
            "beat" => Signal::Beat { curve: CURVES.iter().find(|(n, _)| v["curve"] == *n)?.1, beats: num("beats").filter(|b| (0.05..=256.0).contains(b))? },
            "audio" => {
                let band = LEVELS.iter().position(|n| v["band"] == *n)?;
                match v["each"].as_str() {
                    None | Some("level") => Signal::Level(band),
                    Some("switch") => Signal::Hits { band, each: Each::Switch },
                    Some("random") => Signal::Hits { band, each: Each::Random },
                    Some("randomColor") => Signal::Hits { band, each: Each::RandomColor },
                    _ => return None,
                }
            }
            _ => return None,
        };
        let color = |k: &str| -> Option<[f64; 4]> {
            let c: Vec<f64> = v[k].as_array()?.iter().map(|x| x.as_f64().filter(|n| n.is_finite())).collect::<Option<_>>()?;
            (c.len() >= 3).then(|| [c[0], c[1], c[2], c.get(3).copied().unwrap_or(1.0)])
        };
        let ends = match (num("from"), num("to")) {
            (Some(a), Some(b)) => Ends::Numbers(a, b),
            _ => Ends::Colors(color("from")?, color("to")?),
        };
        let any_color = matches!(signal, Signal::Beat { curve: Curve::RandomColor, .. } | Signal::Hits { each: Each::RandomColor, .. });
        if any_color && matches!(ends, Ends::Numbers(..)) {
            return None;
        }
        Some(Follow { signal, ends, soft: v["soft"] == true })
    }

    /// `name`: the value's own; two that are random do not go together.
    /// `level`: how far it goes from its first end (1: as set, 0: not at all; more: sooner at the other end).
    pub fn value(&self, name: &str, now: &Now, level: f64) -> Value {
        let k = match self.signal {
            Signal::Level(b) => now.levels[b] as f64,
            Signal::Hits { band, each } => {
                let (n, ago) = now.hits[band];
                let p = (ago / if self.soft { now.release.max(0.4) } else { now.attack }).min(1.0);
                match each {
                    Each::Switch => {
                        let at = |n: i64| n.rem_euclid(2) as f64;
                        at(n - 1) + (at(n) - at(n - 1)) * p
                    }
                    Each::Random => step(name, n, p),
                    Each::RandomColor => return self.any_color(name, n, p, level),
                }
            }
            Signal::Beat { curve: curve @ (Curve::Random | Curve::RandomColor), beats } => {
                // (no tempo yet: the first one)
                let b = now.beat.unwrap_or(0.0) / beats;
                let (n, secs) = (b.floor(), beats * 60.0 / now.bpm.max(1.0));
                let p = if self.soft { b - n } else { ((b - n) * secs / now.attack).min(1.0) };
                match curve {
                    Curve::Random if now.beat.is_none() => 0.0,
                    Curve::Random => step(name, n as i64, p),
                    _ => return self.any_color(name, n as i64, p, level),
                }
            }
            Signal::Beat { curve, beats } => match now.beat {
                Some(b) => {
                    let n = (b / beats).floor();
                    along(curve, b / beats - n, n as i64, beats * 60.0 / now.bpm.max(1.0), name, now)
                }
                None => 0.0,
            },
        };
        let k = (k * level).min(1.0);
        match self.ends {
            Ends::Numbers(a, b) => json!(a + (b - a) * k),
            Ends::Colors(a, b) => json!(between(a, b, k)),
        }
    }

    /// On the way (`p`: 0..1) from one random colour to the `n`-th; as opaque as the first end.
    fn any_color(&self, name: &str, n: i64, p: f64, level: f64) -> Value {
        let Ends::Colors(own, _) = self.ends else { return Value::Null };
        json!(between(own, between(random_color(name, n - 1, own[3]), random_color(name, n, own[3]), p), level.min(1.0)))
    }
}

fn between(a: [f64; 4], b: [f64; 4], k: f64) -> [f64; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// On the way (`p`: 0..1) from one random number to the `n`-th.
fn step(name: &str, n: i64, p: f64) -> f64 {
    let (a, b) = (chance(name, n - 1), chance(name, n));
    a + (b - a) * p
}

/// The `n`-th random colour of `name`: strong, and clearly another hue than the one before.
fn random_color(name: &str, n: i64, alpha: f64) -> [f64; 4] {
    let hue = (chance(name, 0) + n as f64 * 0.381_966 + 0.16 * chance(name, n)).rem_euclid(1.0);
    let pale = 0.25 * chance(name, n ^ 0x5555);
    let part = |off: f64| {
        let h = ((hue + off).fract() * 6.0 - 3.0).abs() - 1.0;
        pale + (1.0 - pale) * h.clamp(0.0, 1.0)
    };
    [part(0.0), part(2.0 / 3.0), part(1.0 / 3.0), alpha]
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
        Curve::Random | Curve::RandomColor => step(name, n, (p * secs / now.attack).min(1.0)),
        Curve::RandomCurve => {
            let one = CURVES[(chance(name, n) * 6.0) as usize].1;
            along(one, p, n, secs, name, now)
        }
    }
}

/// The `n`-th random number (0..1) of `name`: the same in every copy of a patch.
pub fn chance(name: &str, n: i64) -> f64 {
    let mut h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_follow() {
        let now = |beat: f64| Now { beat: Some(beat), bpm: 120.0, levels: [0.5, 0.0, 0.0, 1.0], hits: [(0, 9.0); 4], attack: 0.1, release: 0.2 };
        let number = |a: &Follow, name: &str, now: &Now| a.value(name, now, 1.0).as_f64().unwrap();
        let a = |v: Value| Follow::parse(&v).unwrap();
        let beat = |curve: &str, beats: f64| a(json!({"mode": "beat", "curve": curve, "beats": beats, "from": 10, "to": 20}));
        assert_eq!(number(&a(json!({"mode": "audio", "band": "bass", "from": 2, "to": 0})), "x", &now(0.0)), 1.0, "also downwards");
        assert!((number(&beat("sine", 4.0), "x", &now(2.0)) - 20.0).abs() < 1e-9);
        assert_eq!(number(&beat("up", 4.0), "x", &now(5.0)), 12.5);
        assert_eq!((number(&beat("square", 1.0), "x", &now(3.2)), number(&beat("square", 1.0), "x", &now(3.7))), (20.0, 10.0));
        assert!((number(&beat("hit", 1.0), "x", &now(8.2)) - 20.0).abs() < 1e-6, "0.1 s after the beat: the attack is over");
        assert!(number(&beat("hit", 1.0), "x", &now(8.9)) < 13.0);
        assert_eq!(number(&beat("sine", 4.0), "x", &Now::default()), 10.0, "no tempo yet");
        // random: within the range, stays during its time, differs between times and names
        let r = beat("random", 1.0);
        let v: Vec<f64> = (0..50).map(|k| number(&r, "x", &now(k as f64 + 0.5))).collect();
        assert!(v.iter().all(|v| (10.0..=20.0).contains(v)) && v.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(number(&r, "x", &now(3.5)), number(&r, "x", &now(3.9)));
        assert_ne!(number(&r, "x", &now(3.5)), number(&r, "y", &now(3.5)));
        // soft: on the way all the time
        let soft = a(json!({"mode": "beat", "curve": "random", "beats": 1, "from": 10, "to": 20, "soft": true}));
        let (x, y, z) = (number(&soft, "x", &now(3.0)), number(&soft, "x", &now(3.5)), number(&soft, "x", &now(4.0)));
        assert!((y - (x + z) / 2.0).abs() < 1e-9 && x != z);
        // colours: between two, or any; the next one is clearly another
        let c = a(json!({"mode": "beat", "curve": "up", "beats": 1, "from": [0, 0, 0, 1], "to": [1, 0.5, 0, 1]}));
        assert_eq!(c.value("x", &now(0.5), 1.0), json!([0.5, 0.25, 0.0, 1.0]));
        assert_eq!(c.value("x", &now(0.5), 0.0), json!([0.0, 0.0, 0.0, 1.0]), "no intensity: the first end");
        let any = a(json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": [0, 0, 0, 0.5], "to": [1, 1, 1, 1]}));
        let cs: Vec<Vec<f64>> = (0..60).map(|k| serde_json::from_value(any.value("x", &now(k as f64 + 0.5), 1.0)).unwrap()).collect();
        assert!(cs.iter().all(|c| c[3] == 0.5 && c[..3].iter().all(|v| (0.0..=1.0).contains(v))));
        assert!(cs.windows(2).all(|w| (0..3).map(|i| (w[0][i] - w[1][i]).abs()).sum::<f64>() > 0.4), "{:?}", cs);
        assert_eq!(Follow::parse(&json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": 0, "to": 1})), None, "a number has no colour");
        // a step at each hit: the other end, at once or gliding
        let hit = |n: i64, ago: f64| Now { hits: [(n, ago); 4], attack: 0.1, release: 0.4, ..Default::default() };
        let sw = |soft: bool| a(json!({"mode": "audio", "band": "bass", "each": "switch", "soft": soft, "from": 10, "to": 20}));
        assert_eq!((number(&sw(false), "x", &hit(3, 0.2)), number(&sw(false), "x", &hit(4, 0.2))), (20.0, 10.0));
        assert_eq!(number(&sw(true), "x", &hit(3, 0.2)), 15.0);
        let m = beat("randomCurve", 1.0);
        let at: std::collections::BTreeSet<i64> = (0..60).map(|k| (number(&m, "x", &now(k as f64 + 0.3)) * 1000.0) as i64).collect();
        assert!(at.len() >= 4, "several curves: {:?}", at);
        assert_eq!(Follow::parse(&json!({"mode": "beat", "curve": "nope", "beats": 1, "from": 0, "to": 1})), None);
        assert_eq!(Follow::parse(&json!(null)), None);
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
