//! `Beat`: the show's tempo and sound levels as they are heard, and what was chosen for them; `Now` is a moment of it.

use std::sync::Arc;
use std::time::Instant;

use laterna_algo_audio_beat::{Estimate, Grid, Tempo};
use laterna_show_types::time::ShowSeconds;
use laterna_core::api::command::BeatCommand;
use laterna_core::api::snapshot::{BeatPage, BeatView, Loudness, SoundInput};
use laterna_core::show::published::Reader;
use laterna_core::show::state::MusicSongId;
use parking_lot::Mutex;

use crate::playing::music::PlayingMusic;
use crate::playing::songs::Songs;
use crate::playing::timelines::LiveTimelines;
use super::by_hand::ByHand;
use super::music_sound::MusicSound;

/// Chosen by command, kept in the show's state ("beat").
pub use laterna_core::show::state::BeatSettings as Settings;

struct State {
    settings: Settings,
    tempo: Tempo,
    /// over the tempo of the music player's song
    by_hand: Option<ByHand>,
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

impl State {
    /// What the input has at `t` (`Beat::time`).
    fn heard(&self, t: f64) -> Now {
        let grid = self.tempo.grid();
        Now {
            beat: grid.map(|grid| grid.beat(t)),
            bpm: grid.map_or(0.0, |grid| grid.bpm()),
            levels: self.levels,
            hits: self.hits.map(|(count, at)| (count, (t - at).max(0.0))),
            attack: self.settings.attack,
            release: self.settings.release,
        }
    }
}

/// The show's beat and sound: one input for the whole show (device and channels, chosen by command; patches that
/// listen themselves get it too), one tempo, one attack and release. What listens to the input reports here
/// (`wanted`, `opened`, `heard`, `found`); `Beat` itself opens no device.
///
/// The tempo is found in the last 12 s of sound, once a second (`found`), with the one of the bar, or set by TAP,
/// which turns the detection off until "auto"; ×2 / ÷2 and RESYNC (now is the one) correct either. Without a clear
/// beat the last tempo goes on. The levels (bass, mid, high, all) are 0..1 of the loudest of the last seconds.
///
/// While the music player plays, all of it is that of its song instead, unless a device is chosen as the input. A song without a
/// clear beat has the input's tempo. What is set by hand over a song's tempo holds until the next song (`ByHand`).
pub struct Beat {
    epoch: Instant,
    state: Mutex<State>,
    music: Option<MusicBeat>,
}

/// Where the beat of the music player's song comes from.
#[derive(Clone)]
pub struct MusicBeat {
    pub clock: Arc<LiveTimelines>,
    pub music: Reader<PlayingMusic>,
    pub songs: Arc<Songs>,
}

impl MusicBeat {
    /// The song that is heard when the show clock is at `show_time`, its beat and its sound (None: no music plays).
    fn now(&self, show_time: ShowSeconds, settings: &Settings) -> Option<(MusicSongId, Now)> {
        let run = self.music.get().heard(show_time)?;
        let now = self.songs.music_now(&run, run.position(show_time), settings.attack, settings.release)?;
        Some((run.song, now))
    }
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
        Beat { epoch: Instant::now(), state: Mutex::new(State { settings, tempo: Tempo::default(), by_hand: None, levels: [0.0; 4], hits: [(0, 0.0); 4], devices: vec![], look: true, error: None, silent: false, loudness: None }), music: None }
    }

    /// ... that follows the music player while it plays.
    pub fn with_music(settings: Settings, music: MusicBeat) -> Beat {
        Beat { music: Some(music), ..Beat::new(settings) }
    }

    /// Seconds, as `now` takes them.
    pub fn time(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    /// The beat and the sound now.
    pub fn now(&self) -> Now {
        self.at(self.music.as_ref().map(|music| music.clock.seconds()).unwrap_or_default(), self.time())
    }

    /// The beat and the sound when the show clock is at `show_time`, and this one at `t` (`time`).
    pub fn at(&self, show_time: ShowSeconds, t: f64) -> Now {
        let state = self.state.lock();
        let input = state.heard(t);
        let Some((song, now)) = self.song(show_time, &state) else { return input };
        if let Some(grid) = state.by_hand.as_ref().filter(|by_hand| by_hand.is_over(song)).and_then(ByHand::grid) {
            return Now { beat: Some(grid.beat(t)), bpm: grid.bpm(), ..now };
        }
        match now.beat {
            Some(_) => now,
            None => Now { levels: now.levels, hits: now.hits, ..input },
        }
    }

    /// The music player's song, if it counts: no device is chosen instead.
    fn song(&self, show_time: ShowSeconds, state: &State) -> Option<(MusicSongId, Now)> {
        let hears_device = !state.settings.input.is_empty() && !state.settings.hears_music_player();
        self.music.as_ref().filter(|_| !hears_device)?.now(show_time, &state.settings)
    }

    fn song_now(&self, state: &State) -> Option<(MusicSongId, Now)> {
        self.song(self.music.as_ref()?.clock.seconds(), state)
    }

    /// The music player's song is heard now, and counts (no device is chosen instead).
    pub fn hears_music(&self) -> bool {
        let state = self.state.lock();
        self.song_now(&state).is_some()
    }

    /// What the music player plays, as an input of `rate` samples a second. None: there is no player.
    pub fn music_sound(&self, rate: f64) -> Option<MusicSound> {
        Some(MusicSound::new(self.music.clone()?, rate))
    }

    /// There is something to show.
    pub fn on(&self) -> bool {
        let state = self.state.lock();
        state.tempo.grid().is_some() || !state.settings.input.is_empty() || self.song_now(&state).is_some()
    }

    /// A command; new settings are returned, to be kept.
    pub fn command(&self, command: BeatCommand) -> Option<Settings> {
        let now = self.time();
        let mut state = self.state.lock();
        let is_of_tempo = !matches!(command, BeatCommand::FindInputs | BeatCommand::Sound(_));
        if let Some((song, own)) = self.song_now(&state).filter(|_| is_of_tempo).and_then(|(song, sound)| Some((song, Grid::new(sound.bpm, now, sound.beat?)))) {
            let by_hand = state.by_hand.take().filter(|by_hand| by_hand.is_over(song));
            state.by_hand.insert(by_hand.unwrap_or_else(|| ByHand::over(song))).command(&command, now, own);
            return None;
        }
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
        let now = self.now();
        BeatView { on: self.on(), bpm: now.bpm, beat: now.beat, levels: now.levels, at: Instant::now(), page: self.page() }
    }

    /// Everything about the tempo and the sound, for controllers that show it all.
    pub fn page(&self) -> BeatPage {
        let now = self.now();
        let state = self.state.lock();
        let song = self.song_now(&state).filter(|(_, sound)| sound.beat.is_some());
        let is_by_hand = song.is_some_and(|(song, _)| state.by_hand.as_ref().is_some_and(|by_hand| by_hand.is_over(song) && by_hand.grid().is_some()));
        BeatPage {
            settings: state.settings.clone(),
            bpm: now.beat.map(|_| now.bpm),
            beat: now.beat,
            from_song: song.is_some() && !is_by_hand,
            auto: if song.is_some() { !is_by_hand } else { state.tempo.auto() },
            confidence: state.tempo.confidence(),
            levels: now.levels,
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
        // (the player stands still: nothing is wrong)
        state.silent = silent && !state.settings.hears_music_player();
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
