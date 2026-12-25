//! What the running show looks like, as one value: published by its owner whenever something changed (at most
//! some 30 times a second), read by every controller without a lock (`SwitcherHandle::snapshot`). Each turns it into its
//! own output (JSON, LEDs, a table).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use laterna_algo_frametime::{Cost, FrameRate};
use serde::Serialize;

pub use laterna_source::{Param, ParamKind, ParamValue};

use laterna_show_types::ids::{BankId, ControlName, MeId, MeName, SceneId};
use crate::api::answer::Answers;
use crate::api::command::{RoutingRevision, ControllerView};
use crate::api::me_view::{MeView, RetryIn};
use laterna_show_mixing::Automix;
use laterna_show_music::MusicView;
use crate::api::render_job::RenderJobView;
use crate::api::song_view::{SongFileView, SoundView};
use laterna_show_timeline::TimelineView;
use crate::api::wizard::WizardView;
use crate::ports::SourceKind;
use crate::show::catalog::Scene;
use crate::show::config::{Group, ShowMes};
use crate::show::routing::route::Route;
use crate::show::routing::surface::Surface;
use crate::show::settings::{AutoRestart, EditorReload, ShowMode, WindowMode};
use laterna_show_types::controls::Values;
use crate::show::state::{BeatSettings, PerFrame, ShowState};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub mes: Vec<MeSnapshot>,
    /// the ME controllers act on
    pub active_me: MeId,
    pub scenes: Arc<Vec<Scene>>,
    pub groups: Vec<Group>,
    /// per scene, in the order of `scenes`
    pub info: Vec<SceneInfo>,
    /// what is kept between runs: the arrangement, the scenes' looks and controls, the MEs as left, the SEL scene
    pub state: Arc<ShowState>,
    /// what the MEs read in every frame (frame rate caps, render scales, restart on take)
    pub per_frame: Arc<PerFrame>,
    pub beat: BeatView,
    /// the scenes that are timelines
    pub timelines: Vec<TimelineView>,
    /// the one open in an editor now
    pub edited_timeline: Option<SceneId>,
    /// what the multiview shows for it
    pub edited_view: crate::api::command::EditedView,
    /// the sound files of the timelines and the music player
    pub songs: Arc<Vec<SongFileView>>,
    /// what the music player does (its playlist and settings: `state`)
    pub music: MusicView,
    /// where the songs are heard
    pub sound: SoundView,
    /// the last lines of the log
    pub log: Vec<String>,
    /// the installation can be changed, or not
    pub mode: ShowMode,
    /// a scene saved in the editor reloads on preview only, or on program too
    pub editor_reload: EditorReload,
    /// there are windows, or not (--headless)
    pub window_mode: WindowMode,
    pub outputs: OutputsView,
    pub controller: ControllerView,
    /// the Speed Editor: what it reports, the page that edits with it, its lights
    pub speed_editor: crate::api::speed_editor::SpeedEditorView,
    /// the render started from Setup, as it last said (None: there was none)
    pub render_job: Option<Arc<RenderJobView>>,
    /// the latest answer to each kind of request
    pub answers: Answers,
}

impl Snapshot {
    /// `scene` and what is known about it.
    pub fn scene(&self, scene: &SceneId) -> Option<(&Scene, &SceneInfo)> {
        let i = self.scenes.iter().position(|s| s.id == *scene)?;
        Some((&self.scenes[i], self.info.get(i)?))
    }

    /// The SEL scene, if it is there.
    pub fn selected(&self) -> Option<&SceneId> {
        self.state.selected().filter(|selected| self.scenes.iter().any(|s| s.id == **selected))
    }
}

#[derive(Clone, Default)]
pub struct MeSnapshot {
    pub name: MeName,
    /// its frame size
    pub size: (i32, i32),
    pub view: Arc<MeView>,
    /// it runs itself (None: automix off)
    pub automix: Option<Automix>,
    /// the bank controllers show
    pub bank: BankId,
}

/// What is known about a scene besides its folder.
#[derive(Clone, Default, Debug)]
pub struct SceneInfo {
    pub kind: SourceKind,
    /// its controls (the first, for every scene: how strongly the sound moves it)
    pub params: Vec<Param>,
    /// the controls are those its running source offers (a cables patch's are known once it ran)
    pub params_known: bool,
    /// its controls include the eight of the laterna camera v1 (laterna-algo-camera): a camera path can fly it
    pub camera: bool,
    /// the values that follow something, as they are now
    pub animation_values: Values,
    /// where each colour's fader is, 0..1, by name
    pub hues: BTreeMap<ControlName, f64>,
    /// restarts on take while its look does not say (`PerFrame::usually_restarts`)
    pub usually_restarts: AutoRestart,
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
    /// settings, tempo, levels, the sound inputs, for controllers that show them all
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
    /// all of it is that of the music player's song
    #[serde(rename = "fromSong")]
    pub from_song: bool,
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
    /// how loud the scenes hear the input (None: no input)
    pub loudness: Option<Loudness>,
}

/// How loud the scenes hear the sound input.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Loudness {
    /// dB, 0: full scale, -60: nothing
    pub peak: f64,
    /// over full scale within the last second
    pub clipping: bool,
    /// what evening it out adds, dB (0: off)
    pub gain: f64,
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
    /// ... and which one it is
    pub revision: RoutingRevision,
    /// the surfaces of the routing in effect
    pub surfaces: Vec<Surface>,
    pub multiview: MultiviewView,
    /// the displays connected now, as show.json counts them
    pub displays: Vec<String>,
    /// the show's frame rate
    pub frame_rate: FrameRate,
    /// the MEs as show.json has them (for their settings; None: no show.json)
    pub show_mes: Option<ShowMes>,
    /// the DeckLink setup (None: built without DeckLink)
    pub setup: Option<WizardView>,
}

/// The outputs that show the multiview, as they are now.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct MultiviewView {
    /// the failed ones and why
    pub down: Vec<(Route, String)>,
    /// when they are tried again
    pub retry_in: RetryIn,
    /// it stopped: why (the MEs go on)
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_beat_counts_on() {
        let at = Instant::now();
        let b = BeatView { beat: Some(4.0), bpm: 120.0, at, ..Default::default() };
        assert_eq!(b.beat_at(at + Duration::from_millis(500)), Some(5.0));
        assert_eq!(BeatView::default().beat_at(at), None);
    }
}
