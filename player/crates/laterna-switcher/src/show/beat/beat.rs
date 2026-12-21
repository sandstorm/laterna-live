//! `Beat`: the show's tempo and sound levels as they are heard, and what was chosen for them; `Now` is a moment of it.

use std::time::Instant;

use laterna_algo_audio_beat::{Estimate, Tempo};
use laterna_core::api::command::BeatCommand;
use laterna_core::api::snapshot::{BeatPage, BeatView, Loudness, SoundInput};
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
    /// how loud the scenes hear the input (None: no input)
    loudness: Option<Loudness>,
}

/// The show's beat and sound: one input for the whole show (device and channels, chosen by command; patches that
/// listen themselves get it too), one tempo, one attack and release. What listens to the input reports here
/// (`wanted`, `opened`, `heard`, `found`); `Beat` itself opens no device.
///
/// The tempo is found in the last 12 s of sound, once a second (`found`), with the one of the bar, or set by TAP,
/// which turns the detection off until "auto"; ×2 / ÷2 and RESYNC (now is the one) correct either. Without a clear
/// beat the last tempo goes on. The levels (bass, mid, high, all) are 0..1 of the loudest of the last seconds.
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
        Beat { epoch: Instant::now(), state: Mutex::new(State { settings, tempo: Tempo::default(), levels: [0.0; 4], hits: [(0, 0.0); 4], devices: vec![], look: true, error: None, silent: false, loudness: None }) }
    }

    /// Seconds, as `now` takes them.
    pub fn time(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    /// The beat and the sound at `t` (`time`).
    pub fn now(&self, t: f64) -> Now {
        let state = self.state.lock();
        let grid = state.tempo.grid();
        Now {
            beat: grid.map(|grid| grid.beat(t)),
            bpm: grid.map_or(0.0, |grid| grid.bpm()),
            levels: state.levels,
            hits: state.hits.map(|(count, at)| (count, (t - at).max(0.0))),
            attack: state.settings.attack,
            release: state.settings.release,
        }
    }

    /// There is something to show.
    pub fn on(&self) -> bool {
        let state = self.state.lock();
        state.tempo.grid().is_some() || !state.settings.input.is_empty()
    }

    /// A command; new settings are returned, to be kept.
    pub fn command(&self, command: BeatCommand) -> Option<Settings> {
        let now = self.time();
        let mut state = self.state.lock();
        match command {
            BeatCommand::Tap => state.tempo.tap(now),
            BeatCommand::Resync => state.tempo.resync(now),
            BeatCommand::Scale { scale } => state.tempo.scale(now, scale.factor()),
            BeatCommand::Bpm { bpm } if bpm > 0.0 => state.tempo.set(now, bpm),
            BeatCommand::AutoTempo { on } => state.tempo.set_auto(on),
            BeatCommand::FindInputs => state.look = true,
            BeatCommand::Sound(changes) => {
                state.settings = state.settings.with(&changes);
                return Some(state.settings.clone());
            }
            BeatCommand::Bpm { .. } => {}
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
        let state = self.state.lock();
        BeatPage {
            settings: state.settings.clone(),
            bpm: state.tempo.grid().map(|grid| grid.bpm()),
            beat: state.tempo.grid().map(|grid| grid.beat(t)),
            auto: state.tempo.auto(),
            confidence: state.tempo.confidence(),
            levels: state.levels,
            devices: state.devices.iter().map(|(name, channels)| SoundInput { name: name.clone(), channels: *channels }).collect(),
            error: state.error.clone(),
            silent: state.silent,
            loudness: state.loudness,
        }
    }

    pub fn settings(&self) -> Settings {
        self.state.lock().settings.clone()
    }

    // What the sound input reports.

    /// The settings, and whether the list of inputs was asked for since the last call.
    pub fn wanted(&self) -> (Settings, bool) {
        let mut state = self.state.lock();
        (state.settings.clone(), std::mem::take(&mut state.look))
    }

    /// The inputs there are: name, channels.
    pub fn set_devices(&self, devices: Vec<(String, u16)>) {
        self.state.lock().devices = devices;
    }

    /// An input was opened (or did not open: why); the levels start again.
    pub fn opened(&self, error: Option<String>) {
        let mut state = self.state.lock();
        state.error = error;
        state.levels = [0.0; 4];
        state.silent = false;
        state.loudness = None;
    }

    /// How loud the scenes hear the input now.
    pub fn loud(&self, loudness: Loudness) {
        self.state.lock().loudness = Some(loudness);
    }

    /// What the tempo finder could not do.
    pub fn failed(&self, error: String) {
        self.state.lock().error = Some(error);
    }

    /// The levels now (bass, mid, high, all; 0..1), whether the input was silent for a while, and per band how many
    /// hits came since the last call.
    pub fn heard(&self, levels: [f32; 4], silent: bool, new_hits: [i64; 4]) {
        let now = self.time();
        let mut state = self.state.lock();
        state.levels = levels;
        state.silent = silent;
        for (hit, new) in state.hits.iter_mut().zip(new_hits).filter(|(_, new)| *new != 0) {
            *hit = (hit.0 + new, now);
        }
    }

    /// The tempo the finder should look near (None: anything).
    pub fn known_bpm(&self) -> Option<f64> {
        self.state.lock().tempo.known()
    }

    /// What the finder found in the sound up to `at` (`time`).
    pub fn found(&self, estimate: Option<Estimate>, at: f64) {
        self.state.lock().tempo.heard(estimate, at);
    }
}
