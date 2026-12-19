//! What the running show looks like, as one value: published by its owner whenever something changed (at most
//! some 30 times a second), read by every control surface without a lock (`Handle::snapshot`). Each surface turns it into its
//! own output (JSON, LEDs, a table).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, Drops, Load, FrameRate, Stage, TimeWindowStats};
use serde::Serialize;
use serde_json::Value;

pub use laterna_source::{Param, ParamKind, ParamValue};

use crate::api::answer::Answers;
use crate::api::command::{ControllerView, SceneId};
use crate::api::wizard::SetupView;
use crate::show::catalog::Scene;
use crate::show::route::Route;
use crate::show::config::Group;
use crate::show::settings::{AlwaysOnTop, AutoRestart, EditorReload, TransitionRate, WindowMode};
use crate::show::state::{BeatSettings, LastOn, PerFrame, ShowState, Values};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub mes: Vec<MeSnapshot>,
    /// the ME control surfaces act on
    pub active: usize,
    pub scenes: Arc<Vec<Scene>>,
    pub groups: Vec<Group>,
    /// per scene, in the order of `scenes`
    pub info: Vec<SceneInfo>,
    /// what is kept between runs: order, buttons, banks, values, presets, follows, the SEL scene
    pub state: Arc<ShowState>,
    /// what the MEs read in every frame (frame rate caps, render scales, restart on take)
    pub per_frame: Arc<PerFrame>,
    pub beat: BeatView,
    /// the last lines of the log
    pub log: Vec<String>,
    /// a scene saved in the editor reloads on preview only, or on program too
    pub editor_reload: EditorReload,
    /// the multiview window floats above other windows
    pub always_on_top: AlwaysOnTop,
    /// there are windows (the multiview, output windows), or not (--headless)
    pub window_mode: WindowMode,
    pub outputs: OutputsView,
    pub controller: ControllerView,
    /// the latest answer to each kind of request
    pub answers: Answers,
}

impl Snapshot {
    /// The scene `id` and what is known about it.
    pub fn scene(&self, id: &str) -> Option<(&Scene, &SceneInfo)> {
        let i = self.scenes.iter().position(|s| s.id == id)?;
        Some((&self.scenes[i], self.info.get(i)?))
    }

    /// The SEL scene, if it is there.
    pub fn sel(&self) -> Option<&str> {
        self.state.sel().filter(|id| self.scenes.iter().any(|s| s.id == *id))
    }
}

#[derive(Clone, Default)]
pub struct MeSnapshot {
    pub name: String,
    /// its frame size
    pub size: (i32, i32),
    pub view: Arc<MeView>,
    /// the bank control surfaces show
    pub bank: usize,
    /// its output window (None: started without windows)
    pub window: Option<OutputWindow>,
}

/// An ME's output window (HDMI) as control surfaces see it.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OutputWindow {
    pub open: bool,
    /// the ME has one (perhaps closed)
    pub has: bool,
    /// the display it goes to (None: a window on the main one)
    pub display: Option<usize>,
}

/// What a DSK (downstream key) does.
#[derive(Clone, Default, Debug)]
pub struct DskView {
    /// its scene
    pub source: Option<SceneId>,
    /// on air (or fading on)
    pub on_air: bool,
    /// 0..1 now
    pub level: f64,
    /// armed: goes on or off air with the next take
    pub tie: bool,
    pub rate: TransitionRate,
}

impl DskView {
    /// It shows (on air, or fading).
    pub fn shows(&self) -> bool {
        self.on_air || self.level > 0.0
    }
}

/// What an ME does: its thread builds it whole every frame and swaps it in (`MeHandle::view`).
#[derive(Clone, Default, Debug)]
pub struct MeView {
    /// on program: the scene and its frame's render time
    pub pgm: Option<(String, Duration)>,
    /// on preview: the scene, its frame's render time, and whether it waits at its first frame (restart on take)
    pub pvw: Option<(String, Duration, bool)>,
    /// AUTO running: how far, 0..1
    pub mix: Option<f64>,
    /// how long an AUTO and an FTB take
    pub rate: TransitionRate,
    pub ftb: f64,
    pub ftb_on: bool,
    /// the ME's brightness 0..1
    pub brightness: f64,
    /// automix takes another background every so many beats (0: off)
    pub automix: u16,
    /// the last second's frame timing
    pub timing: Option<TimeWindowStats>,
    /// the frame rate the ME aims at
    pub frame_rate: FrameRate,
    /// the output window's display refreshes at this rate, which does not fit the frame rate
    pub wrong_hz: Option<f64>,
    /// frames a second, measured over the last second
    pub measured_fps: f64,
    /// when a save in the editor last reloaded the scene on preview (the multiview shows RELOADED for a while)
    pub reloaded: Option<Instant>,
    /// scenes loading (in the background)
    pub loading: Vec<String>,
    /// pictures that did not come, over the last minute
    pub drops: Drops,
    /// the time between two frames: the show's, or the display's if the output window sets the pace
    pub pace: Duration,
    /// a DeckLink card sets the pace: the outputs stage mostly waits for it
    pub clocked: bool,
    /// the window's display refreshes at this rate, which the ME's frames do not divide evenly
    pub uneven_hz: Option<f64>,
    /// the ME stopped: why
    pub error: Option<String>,
    /// what is wrong now while the ME goes on: crashed scenes it shows, failed outputs, a crash of its own
    pub warnings: Vec<String>,
    /// its failed outputs and why
    pub down: Vec<(Route, String)>,
    /// seconds until they are tried again (0: trying)
    pub retry_in: u64,
    pub dsks: Vec<DskView>,
}

impl MeView {
    /// What is on program and preview, once nothing is loading (None: not settled, or both black).
    pub fn on(&self) -> Option<LastOn> {
        let on = (self.pgm.as_ref().map(|p| p.0.clone()), self.pvw.as_ref().map(|p| p.0.clone()));
        (self.loading.is_empty() && on != (None, None)).then_some(on)
    }

    /// What the scene on air and this ME use of a frame (None: not measured yet). `cost`: the scene's; `cap`: its
    /// frame rate cap (0: none); `gpu`: the part of the GPU's time that everything running takes.
    pub fn load(&self, cost: &Cost, cap: f32, gpu: f32) -> Option<Load> {
        let w = self.timing.as_ref().filter(|_| !self.pace.is_zero())?;
        let pace = self.pace;
        // a DeckLink card's queue is waited for in the outputs stage
        let work = w.mean.work() - if self.clocked { w.mean.get(Stage::Outputs) } else { Duration::ZERO };
        let per_render = if cap > 0.0 { pace.max(Duration::from_secs_f32(1.0 / cap)) } else { pace };
        Some(Load { patch: cost.mean.div_duration_f32(per_render), mixer: work.div_duration_f32(pace), gpu: cost.gpu.map(|_| gpu) })
    }
}

/// What is known about a scene besides its folder.
#[derive(Clone, Default, Debug)]
pub struct SceneInfo {
    /// "cables", "isf" or "shadertoy"
    pub kind: &'static str,
    /// its controls (the first, for every scene: how strongly the sound moves it)
    pub params: Vec<Param>,
    /// the controls are those its running source offers (a cables patch's are known once it ran)
    pub params_known: bool,
    /// the values that follow something, as they are now
    pub follow_values: Values,
    /// where each colour's fader is, 0..1, by name
    pub hues: BTreeMap<String, f64>,
    /// restarts on take
    pub auto_restart: AutoRestart,
    /// why it does not run (it failed to load, crashed)
    pub note: Option<String>,
    /// its cost when it last ran, and whether it runs now
    pub cost: Option<(Cost, bool)>,
}

/// The tempo and the sound at the moment of the snapshot.
#[derive(Clone, Debug)]
pub struct BeatView {
    /// there is something to show (a tempo, or a sound input)
    pub on: bool,
    pub bpm: f64,
    /// the beat now (None: no tempo yet)
    pub beat: Option<f64>,
    pub levels: [f32; 4],
    /// when it was taken
    pub at: Instant,
    /// settings, tempo, levels, the sound inputs, for control surfaces that show them all
    pub page: BeatPage,
}

impl Default for BeatView {
    fn default() -> BeatView {
        BeatView { on: false, bpm: 0.0, beat: None, levels: [0.0; 4], at: Instant::now(), page: BeatPage::default() }
    }
}

impl BeatView {
    /// The beat at `t` (between two snapshots: counted on at the tempo).
    pub fn beat_at(&self, t: Instant) -> Option<f64> {
        Some(self.beat? + t.saturating_duration_since(self.at).as_secs_f64() * self.bpm / 60.0)
    }
}

/// The tempo, the sound and what was chosen for them, all of it. As JSON: the settings' fields beside the others.
#[derive(Clone, Default, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BeatPage {
    #[serde(flatten)]
    pub settings: BeatSettings,
    /// None: no tempo yet
    pub bpm: Option<f64>,
    pub beat: Option<f64>,
    /// the tempo follows the sound (else only taps)
    pub auto: bool,
    /// how sure the tempo finder is, 0..1
    pub confidence: f64,
    /// bass, mid, high, all; 0..1
    pub levels: [f32; 4],
    /// the sound inputs of this computer
    pub devices: Vec<SoundInput>,
    pub error: Option<String>,
    /// the input is open and delivers nothing but silence
    pub silent: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundInput {
    pub name: String,
    pub channels: u16,
}

/// The outputs: routing, windows, devices.
#[derive(Clone, Default, Debug)]
pub struct OutputsView {
    /// the routing in effect
    pub routes: Vec<Route>,
    /// the displays connected now, as show.json counts them
    pub displays: Vec<String>,
    /// the show's frame rate
    pub frame_rate: FrameRate,
    /// the MEs as show.json has them (for their settings; None: no show.json)
    pub show_mes: Option<Value>,
    /// the DeckLink setup (None: built without DeckLink)
    pub setup: Option<SetupView>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_algo_frametime::{Times, STAGES};

    #[test]
    fn load_of_the_scene_on_air() {
        let ms = Duration::from_millis;
        let w = TimeWindowStats { fps: 50.0, mean: Times([ms(1); STAGES]), ..Default::default() };
        let v = MeView { pace: ms(20), timing: Some(w), ..Default::default() };
        let cost = Cost { mean: ms(5), gpu: Some(ms(1)), ..Default::default() };
        let l = v.load(&cost, 0.0, 0.5).unwrap();
        assert!((l.patch - 0.25).abs() < 1e-6 && (l.mixer - 0.3).abs() < 1e-6 && l.gpu == Some(0.5), "{:?}", l);
        assert!((v.load(&cost, 10.0, 0.5).unwrap().patch - 0.05).abs() < 1e-6, "capped: 100 ms per render");
        assert!(MeView::default().load(&cost, 0.0, 0.5).is_none(), "not measured yet");
    }

    #[test]
    fn the_beat_counts_on() {
        let at = Instant::now();
        let b = BeatView { beat: Some(4.0), bpm: 120.0, at, ..Default::default() };
        assert_eq!(b.beat_at(at + Duration::from_millis(500)), Some(5.0));
        assert_eq!(BeatView::default().beat_at(at), None);
    }
}
