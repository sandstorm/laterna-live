//! `Beat`: the show's tempo and sound levels as they are heard, and what was chosen for them; `Now` is a moment of it.

use std::time::Instant;

use laterna_algo_audio_beat::{Estimate, Tempo};
use laterna_core::api::command::BeatCommand;
use laterna_core::api::snapshot::{BeatPage, BeatView, SoundInput};
use parking_lot::Mutex;

/// Chosen by command, kept in the show's state ("beat").
pub use laterna_core::show::state::BeatSettings as Settings;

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
        let s = self.state.lock();
        Now { beat: s.tempo.grid().map(|g| g.beat(t)), bpm: s.tempo.grid().map_or(0.0, |g| g.bpm()), levels: s.levels, hits: s.hits.map(|(n, at)| (n, (t - at).max(0.0))), attack: s.settings.attack, release: s.settings.release }
    }

    /// There is something to show.
    pub fn on(&self) -> bool {
        let s = self.state.lock();
        s.tempo.grid().is_some() || !s.settings.input.is_empty()
    }

    /// A command; new settings are returned, to be kept.
    pub fn command(&self, c: BeatCommand) -> Option<Settings> {
        let now = self.time();
        let mut s = self.state.lock();
        match c {
            BeatCommand::Tap => s.tempo.tap(now),
            BeatCommand::Resync => s.tempo.resync(now),
            BeatCommand::Scale(by) if by == 2.0 || by == 0.5 => s.tempo.scale(now, by),
            BeatCommand::Bpm(bpm) if bpm > 0.0 => s.tempo.set(now, bpm),
            BeatCommand::Auto(on) => s.tempo.set_auto(on),
            BeatCommand::Look => s.look = true,
            BeatCommand::Settings(v) => {
                s.settings = s.settings.with(&v);
                return Some(s.settings.clone());
            }
            BeatCommand::Scale(_) | BeatCommand::Bpm(_) => {}
        }
        None
    }

    /// For the snapshot.
    pub fn view(&self) -> BeatView {
        let now = self.now(self.time());
        BeatView { on: self.on(), bpm: now.bpm, beat: now.beat, levels: now.levels, at: Instant::now(), page: self.page() }
    }

    /// Everything about the tempo and the sound, for control surfaces that show it all.
    pub fn page(&self) -> BeatPage {
        let t = self.time();
        let s = self.state.lock();
        BeatPage {
            settings: s.settings.clone(),
            bpm: s.tempo.grid().map(|g| g.bpm()),
            beat: s.tempo.grid().map(|g| g.beat(t)),
            auto: s.tempo.auto(),
            confidence: s.tempo.confidence(),
            levels: s.levels,
            devices: s.devices.iter().map(|(name, channels)| SoundInput { name: name.clone(), channels: *channels }).collect(),
            error: s.error.clone(),
            silent: s.silent,
        }
    }

    // What the sound input reports.

    /// The settings, and whether the list of inputs was asked for since the last call.
    pub fn wanted(&self) -> (Settings, bool) {
        let mut s = self.state.lock();
        (s.settings.clone(), std::mem::take(&mut s.look))
    }

    /// The inputs there are: name, channels.
    pub fn set_devices(&self, devices: Vec<(String, u16)>) {
        self.state.lock().devices = devices;
    }

    /// An input was opened (or did not open: why); the levels start again.
    pub fn opened(&self, error: Option<String>) {
        let mut s = self.state.lock();
        s.error = error;
        s.levels = [0.0; 4];
        s.silent = false;
    }

    /// What the tempo finder could not do.
    pub fn failed(&self, error: String) {
        self.state.lock().error = Some(error);
    }

    /// The levels now (bass, mid, high, all; 0..1), whether the input was silent for a while, and per band how many
    /// hits came since the last call.
    pub fn heard(&self, levels: [f32; 4], silent: bool, new_hits: [i64; 4]) {
        let now = self.time();
        let mut s = self.state.lock();
        s.levels = levels;
        s.silent = silent;
        for (h, n) in s.hits.iter_mut().zip(new_hits).filter(|(_, n)| *n != 0) {
            *h = (h.0 + n, now);
        }
    }

    /// The tempo the finder should look near (None: anything).
    pub fn known_bpm(&self) -> Option<f64> {
        self.state.lock().tempo.known()
    }

    /// What the finder found in the sound up to `at` (`time`).
    pub fn found(&self, e: Option<Estimate>, at: f64) {
        self.state.lock().tempo.heard(e, at);
    }
}
