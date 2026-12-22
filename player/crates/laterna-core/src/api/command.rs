//! What a control surface asks of the running show: one `Command` type for every surface (a page, a controller, a
//! keyboard, a script), as Rust values or as JSON (`command_json`); what only the show's own parts send is an
//! `InternalCommand`. A scene is always named by its id (`SceneId`), never by its place in the catalog, which a
//! rescan changes. What only a window shell does (quit, capture the multiview, a keyboard cursor) is not a command.

use std::path::PathBuf;
use std::time::Duration;

use laterna_algo_frametime::FrameRate;
use laterna_source::ParamValue;
use serde::{Deserialize, Serialize};

use crate::api::answer::RequestId;
use crate::api::wizard::WizardAnswer;
use crate::show::route::Route;
use crate::show::surface::Surface;
use crate::show::output_window::WindowId;
use crate::show::settings::{EditorReload, FullScreen, ShowMode};
use crate::show::automix::Automix;
use crate::show::brightness::Brightness;
use crate::show::color_wheel::Harmony;
use crate::show::config::{MeName, NewGroup};
use crate::show::state::{AfterSong, Animation, Arrangement, MusicSongId, SceneLook, SoundOutputId, SoundOutputs, SoundSettings};
use crate::show::timeline::TimelineEdit;

/// A scene by its id: its folder below the show root (`Scene::id`). As JSON: the id as text.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SceneId(pub String);

impl SceneId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Maps keyed by `SceneId` are looked up by `&str`.
impl std::borrow::Borrow<str> for SceneId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for SceneId {
    fn from(s: &str) -> SceneId {
        SceneId(s.to_string())
    }
}

/// An ME by its place in the show (show.json's order; the MEs do not change while the show runs). As JSON: the
/// index.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeId(pub usize);

impl MeId {
    pub fn index(self) -> usize {
        self.0
    }
}

/// A downstream key (DSK) of an ME by its place, from 0 (its row and feed: "dsk1" for 0).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DskId(pub u8);

impl DskId {
    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// Its row's and feed's name: "dsk1", "dsk2", …
    pub fn name(self) -> String {
        format!("dsk{}", self.0 + 1)
    }
}

/// A bank of an ME's grid by its place, from 0 (the control surfaces show one at a time).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BankId(pub u8);

impl BankId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A preset slot of a scene, from 1 (as the pads and the page number them) to `PRESETS`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PresetSlot(pub u8);

impl PresetSlot {
    pub fn number(self) -> usize {
        self.0 as usize
    }
}

/// The tempo halved or doubled (the beat keeps its place in the bar).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum TempoScale {
    Half,
    Double,
}

impl TempoScale {
    pub fn factor(self) -> f64 {
        match self {
            TempoScale::Half => 0.5,
            TempoScale::Double => 2.0,
        }
    }
}

/// What a control surface asks of the show. Its JSON names the target first, then what to do (`"do"`) and its
/// values: `{"me": 0, "do": "cue", "scene": "led/x"}`, `{"me": 0, "dsk": 1, "do": "arm", "scene": "lt/a", "armed":
/// true}`, `{"scene": "led/x", "do": "setValue", "name": "speed", "value": 0.5}`, `{"do": "tap"}` (command_json.rs).
/// The commands that wait for an answer (they carry a `RequestId`) have no JSON: their sender chooses the id.
#[derive(PartialEq, Debug)]
pub enum Command {
    Me(MeId, MeCommand),
    Scene(SceneId, SceneCommand),
    /// the timeline that is this scene
    Timeline(SceneId, TimelineCommand),
    Music(MusicCommand),
    Outputs(OutputCommand),
    Show(ShowCommand),
}

/// What only the show's own parts send: the windows' reports, what a hardware surface shows, a scene saved or
/// edited in the editor. There is no JSON for it: a page cannot send one.
#[derive(PartialEq, Debug)]
pub enum InternalCommand {
    /// the operator closed this window (its close button)
    WindowClosed(WindowId),
    /// the displays connected now, in the order `DisplayId` counts them
    Displays(Vec<String>),
    /// what a hardware control surface shows (the multiview shows it too)
    Surface(SurfaceView),
    /// a sound file came into a timeline's folder or the music player's
    SongAdded,
    /// the timelines and the music player may use the sound files in this folder (a whole path that was looked at)
    LinkSongFolder(PathBuf),
    /// a scene was saved (the editor): reloaded where it runs
    SceneSaved(SceneId),
    /// a source parameter of the scene set live in the running copies, not kept (the editor: "port/<op>/<port>")
    Live { scene: SceneId, param: String, value: ParamValue },
    /// what the Speed Editor reports now (`SpeedEditorInput::device` None: it is gone)
    SpeedEditor(crate::api::speed_editor::SpeedEditorInput),
    /// how far the render started from Setup is (None: there is none)
    RenderJob(Option<crate::api::render_job::RenderJobView>),
}

impl Command {
    /// Whether it changes the installation, puts test images on air or a test sound on the loudspeakers: refused while the show is in `ShowMode::Show`.
    /// What plays the show, sets up scenes and helps when an output fails is always there. Sound files (an upload, a linked
    /// folder; they come over HTTP and as `InternalCommand`s, not here) are content of the timelines and the music player, set
    /// up on the fly as scenes are: never refused.
    pub fn needs_setup(&self) -> bool {
        match self {
            Command::Me(..) | Command::Scene(..) | Command::Timeline(..) | Command::Music(..) => false,
            Command::Outputs(command) => match command {
                OutputCommand::Route { .. } | OutputCommand::Identify { .. } | OutputCommand::DelayTest { .. } | OutputCommand::Setup { request: WizardRequest::Start { .. } | WizardRequest::Answer { .. }, .. } => true,
                // (an output window is an output of the installation, saved in show.json; a key pressed by mistake must not
                // take one on air away)
                OutputCommand::Fullscreen { .. } | OutputCommand::ShowWindow { .. } => true,
                OutputCommand::Setup { request: WizardRequest::Look | WizardRequest::Cancel, .. } | OutputCommand::Retry(_) => false,
                // (the alarms' remedies for a display that does not fit the show's rate, as Retry is for a failed output; neither
                // is saved: ShowRate holds until the show ends, DisplayRate is the display's own)
                OutputCommand::DisplayRate { .. } | OutputCommand::ShowRate { .. } => false,
            },
            Command::Show(command) => match command {
                ShowCommand::AddGroup { .. } | ShowCommand::SetSoundOutputs { .. } | ShowCommand::TestSound { .. } => true,
                ShowCommand::Rescan | ShowCommand::NewTimeline { .. } | ShowCommand::UnlinkSongFolder { .. } | ShowCommand::SetArrangement { .. } | ShowCommand::SetLook { .. } => false,
                ShowCommand::Beat(_) | ShowCommand::Select { .. } | ShowCommand::ActiveMe { .. } | ShowCommand::Bank { .. } => false,
                ShowCommand::SpeedEditorLights { .. } | ShowCommand::SetEditorReload { .. } | ShowCommand::SetMode { .. } | ShowCommand::FindSoundDevices | ShowCommand::EditTimeline { .. } | ShowCommand::CloseTimeline { .. } => false,
            },
        }
    }
}

/// What a `SwitcherHandle` carries: a surface's command, or one of the show's own parts'.
#[derive(PartialEq, Debug)]
pub enum Inbound {
    Command(Command),
    Internal(InternalCommand),
}

impl From<Command> for Inbound {
    fn from(c: Command) -> Inbound {
        Inbound::Command(c)
    }
}

impl From<InternalCommand> for Inbound {
    fn from(c: InternalCommand) -> Inbound {
        Inbound::Internal(c)
    }
}

/// What an ME does, as on an ATEM.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MeCommand {
    /// the scene on preview (once it is loaded)
    Cue { scene: SceneId },
    /// the scene straight on air (a hot cut; preview stays)
    Program { scene: SceneId },
    /// preview and program swap at once (with the tied DSKs)
    Cut,
    /// preview dissolves over program at the ME's rate, then they swap
    Auto,
    /// the transition bar (T-bar) stands here: preview is mixed over program as far as it is moved from where it rests; at
    /// its other end the two swap, and it rests there from then on
    TransitionBar { position: crate::show::transition_bar::BarPosition },
    /// fade to black (true), or back
    FadeToBlack { on: bool },
    /// the transition rate, ±0.25 s
    RateUp,
    RateDown,
    /// a downstream key (its JSON names the DSK beside the ME: `{"me": 0, "dsk": 1, "do": …}`)
    #[serde(skip)]
    Dsk { dsk: DskId, command: DskCommand },
    /// all the ME sends out, 0..1 (kept in the show's state)
    Brightness { brightness: Brightness },
    /// the ME runs itself from now on, this way (None: off)
    Automix { automix: Option<Automix> },
    /// every background the ME shows takes the colours of the one on program (true; if that has none,
    /// of the next one that has; kept in the show's state), or each
    /// its own again
    KeepColors { on: bool },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DskCommand {
    /// the scene as the DSK's source
    Source { scene: SceneId },
    /// the scene as the DSK's source, armed for the next CUT or AUTO (true) or not
    Arm { scene: SceneId, armed: bool },
    /// on (true) or off air at once
    Cut { on_air: bool },
    /// fades on (true) or off at its own rate
    Auto { on_air: bool },
    /// its own rate, ±0.25 s
    RateUp,
    RateDown,
}

/// The controls of a scene (a SEL strip, faders).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SceneCommand {
    /// a control's value (kept; an event fires once)
    SetValue { name: String, value: ParamValue },
    /// a colour's fader: its hue, 0..1
    Hue { name: String, pos: f64 },
    /// what moves the value from now on: the beat or the sound (None: fixed again)
    SetAnimation { name: String, animation: Option<Animation> },
    /// the button over a fader: fixed, the beat, the sound, fixed again
    CycleAnimation { name: String },
    /// how the scene's colours are connected from now on (None: each on its own)
    SetHarmony { harmony: Option<Harmony> },
    StorePreset { slot: PresetSlot },
    RecallPreset { slot: PresetSlot },
    /// every value back to its default
    Reset,
    /// new floats, colours and points within their ranges (but those pinned)
    Randomize,
    /// randomizing leaves the value as it is (true), or not
    Pin { name: String, pinned: bool },
}

/// The show's outputs: routing, output windows, devices.
#[derive(PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum OutputCommand {
    /// a new routing, applied to the running MEs and saved in show.json (answer: `Answers::route`)
    #[serde(skip)]
    Route { id: RequestId, request: RouteRequest },
    /// these outputs show the test image for the next moment (asked again as long as it is wanted)
    Identify { outputs: Vec<IdentifyRequest> },
    /// the sound's delay measured against the picture: `DELAY_TEST_FLASHES` white frames on this output, above all it shows, a
    /// second apart; each with a click on the PA for the same frame of the show clock. A camera and a microphone where the audience
    /// is say how much earlier the click is heard than the flash is seen
    DelayTest { output: Route },
    /// the outputs that failed are tried again now (answer: `Answers::retry`)
    #[serde(skip)]
    Retry(RequestId),
    /// the ME's first window open and full screen, or no longer full screen (an ME without a window gets one)
    Fullscreen { me: MeId, on: FullScreen },
    /// the ME's first window open or closed (an ME without a window gets one)
    ShowWindow { me: MeId, open: bool },
    /// the display of the ME's first window gets a refresh rate that fits the show
    DisplayRate { me: MeId },
    /// the show runs at the refresh rate of the display of the ME's first window (until it ends)
    ShowRate { me: MeId },
    /// the DeckLink setup started, answered, cancelled or looked at (answer: `Answers::setup`; what it shows:
    /// `OutputsView::setup`)
    #[serde(skip)]
    Setup { id: RequestId, request: WizardRequest },
}

/// What a routing request asks for: all of it, or nothing.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct RouteRequest {
    /// all outputs from now on, on the names the MEs have then
    pub routes: Vec<Route>,
    /// the surfaces from now on (None: as they are); the routes on them follow them (`surface::normalized`)
    pub surfaces: Option<Vec<Surface>>,
    /// the show's frame rate from now on (None: as it is)
    pub frame_rate: Option<FrameRate>,
    /// the show's MEs from now on (None: as they are)
    pub mes: Option<Vec<MeEdit>>,
    /// only trims and sections changed (sent while one is dragged)
    pub adjust: bool,
    /// the operator knows that the show, or an ME, starts again if this takes it (`restart::Drastic`); else such a routing is refused
    pub restart: bool,
    /// the routing it was edited from: refused if another one was applied since (None: not checked, as for an adjustment)
    pub revision: Option<RoutingRevision>,
}

/// Which routing is in effect: one more with every routing applied, also a window opened or closed; an adjustment (a trim, a
/// section dragged) keeps it. Two devices that edit the routing then do not overwrite each other's. Counts from 0 in each run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RoutingRevision(pub u64);

impl RoutingRevision {
    pub fn next(self) -> RoutingRevision {
        RoutingRevision(self.0 + 1)
    }
}

/// Why a routing edited from an older one is refused.
pub const CHANGED_ELSEWHERE: &str = "the routing changed on another device";

/// How a routing went: applied (and saved), refused, applied in part (the outputs that opened run), or saved for the
/// start that follows now.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct RouteAnswer {
    pub error: Option<String>,
    pub partly: bool,
    pub saved: bool,
    /// the show ends now and starts again with it
    pub restarts: bool,
    /// refused as it was edited from an older routing (`CHANGED_ELSEWHERE`): the page takes the routing again
    pub stale: bool,
    /// the routing in effect with it
    pub revision: RoutingRevision,
}

/// How many flashes a delay test has (`OutputCommand::DelayTest`), a second apart.
pub const DELAY_TEST_FLASHES: u32 = 8;

/// An output that shows the test image: its route, the words for it (name, connection), flashing or not.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct IdentifyRequest {
    pub route: Route,
    pub lines: [String; 2],
    #[serde(default)]
    pub flash: bool,
    /// a grid over the ME's whole picture instead, of which the output shows its section: for lining up displays
    #[serde(default)]
    pub grid: bool,
}

/// A step of the DeckLink setup. As JSON: `{"do": "start", "simulate": false}`, `{"do": "answer", "n": 3, "answer":
/// {"pick": 1}}`, `{"do": "cancel"}`, `{"do": "look"}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum WizardRequest {
    /// a surface shows it (the setup ends when none has for a while)
    Look,
    /// with a made-up card (`simulate`) or the real ones
    Start {
        #[serde(default)]
        simulate: bool,
    },
    /// the answer to question `n`
    Answer { n: u64, answer: WizardAnswer },
    Cancel,
}

/// What a timeline does: it plays with the show clock from `Play` to `Stop`, on air or not; a cut neither starts nor
/// stops it. On program it is locked: edits are refused, from every surface, until it is unlocked.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TimelineCommand {
    /// from where it stands; another one that plays songs fades out, so that two are never heard for long
    Play,
    /// stands where it is
    Stop,
    /// its songs fade out while it plays on for some seconds, then it stands
    FadeOut,
    /// to `at` seconds from its start, playing or standing as before
    Seek { at: f64 },
    /// an editor's playhead is at `at` seconds while it is moved by hand (standing, not playing): the monitor outputs follow it
    /// like tape (`SoundRole::Monitor`). `moment`: when it was there, seconds of the page's own clock (the pitch comes from these, not
    /// from when the command arrived). Said about every 20 ms while it moves; the timeline itself does not move by this
    Scrub { at: f64, moment: f64 },
    /// unlocked (false): edits go on air at once, until it leaves program or is locked again
    Lock { locked: bool },
    /// a file of a linked folder (`<the folder's name>/<its path in there>`) among the timeline's sound files: it is read
    AddSongFile { file: String },
    /// changes made together: all of them, or none if one is refused
    Edit { edits: Vec<TimelineEdit> },
}

/// What the multiview shows while a timeline is edited (the Speed Editor's FULL VIEW).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum EditedView {
    /// the previews of the MEs the timeline is on fill it
    #[default]
    Timeline,
    /// the active ME's preview fills it, whatever is on it (the source of the Speed Editor's Source mode)
    Preview,
    /// its rows, as without an editor
    Tiles,
}

/// How long a timeline counts as edited after an editor said so (`ShowCommand::EditTimeline`): one that is gone says nothing more.
pub const EDITED_FOR: Duration = Duration::from_secs(3);

/// The show's one music player, independent of what the MEs show. One music at a time: it and the timelines with songs fade
/// each other out.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MusicCommand {
    /// from where it stands; not while a timeline that is on air plays its songs
    PlayMusic,
    /// stands where it is
    PauseMusic,
    /// it gets quieter for some seconds, then it stands
    FadeOutMusic,
    /// the next song crossfades over the one that plays; if none does, it starts
    NextSong,
    /// while music plays, the song comes next; else it starts
    ChooseSong { song: MusicSongId },
    /// to `at` seconds of the song, playing or standing as before
    SeekMusic { at: f64 },
    /// sound files (`MusicSong::file`) at the end of the playlist
    AddSongs { files: Vec<String> },
    /// the playlist is the linked folder `folder` from now on: its sound `files` (`MusicSong::file`), whichever there are now
    PlayFolder { folder: String, files: Vec<String> },
    /// out of the playlist (its file stays); not the one that plays
    DropSong { song: MusicSongId },
    /// before the song `before` (None: to the end)
    MoveSong { song: MusicSongId, before: Option<MusicSongId> },
    /// 0..1
    SetMusicVolume { volume: f64 },
    SetAfterSong { after: AfterSong },
    /// songs are played louder or quieter, so that all are about as loud; the files stay as they are
    MatchLoudness { on: bool },
    /// the show's sound outputs it is heard on
    SetMusicOutputs { outputs: Vec<SoundOutputId> },
}

/// The show as a whole.
#[derive(PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ShowCommand {
    /// the show's folders looked at again
    Rescan,
    /// an empty timeline as a scene `name` of the group `group`
    NewTimeline { group: String, name: String },
    /// the grid's layout (order, buttons, banks), in effect at once
    SetArrangement { arrangement: Arrangement },
    /// how a scene is set up (role, name, restart on take, frame rate cap, render scale), in effect at once
    SetLook { scene: SceneId, look: SceneLook },
    /// the tempo and the sound (its JSON is that of the `BeatCommand`: `{"do": "tap"}`)
    #[serde(skip)]
    Beat(BeatCommand),
    /// where songs are heard from now on, kept in the show's state
    SetSoundOutputs { outputs: SoundOutputs },
    /// this computer's sound devices looked for again
    FindSoundDevices,
    /// the linked folder of sound files called `name` is no longer one; its files stay on the disk
    UnlinkSongFolder { name: String },
    /// a short chime on this sound output
    TestSound { output: SoundOutputId },
    /// the SEL scene, whose controls a SEL strip and faders show
    Select { scene: Option<SceneId> },
    /// the ME control surfaces act on
    ActiveMe { me: MeId },
    /// the bank (`banks`) an ME shows on control surfaces
    Bank { me: MeId, bank: BankId },
    /// this timeline is open in an editor: its previews fill the multiview. Said again and again while it is (it holds for
    /// `EDITED_FOR`); while another one holds, it waits
    EditTimeline {
        scene: SceneId,
        #[serde(default)]
        view: EditedView,
    },
    /// the editor of this timeline closed it
    CloseTimeline { scene: SceneId },
    /// a scene saved in the editor reloads on preview only, or on program too
    SetEditorReload { reload: EditorReload },
    /// the installation can be changed from now on, or no longer (on every surface)
    SetMode { mode: ShowMode },
    /// the Speed Editor's keys and wheel are for `page` (its Timelines screen), these keys light and the wheel reports as `wheel`
    /// says. Said again and again while it is (it holds for `speed_editor::HOLDS_FOR`); `take`: another page that holds it gives it up
    SpeedEditorLights {
        page: crate::api::speed_editor::PageId,
        lights: Vec<crate::api::speed_editor::SpeedEditorKey>,
        #[serde(default)]
        wheel: crate::api::speed_editor::SpeedEditorWheel,
        take: bool,
    },
    /// one more folder of scenes for the show (show.json's "groups"), while it plays (answer: `Answers::group`)
    #[serde(skip)]
    AddGroup { id: RequestId, group: NewGroup },
}

/// An ME as it is to be saved: its name before (None: a new ME), its name, size, DSKs and frame rate (None: not
/// set, the show's). Its JSON is that of show.json's "mes", with "was".
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeEdit {
    pub was: Option<MeName>,
    pub name: MeName,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub dsks: Option<u32>,
    #[cfg_attr(feature = "ts", ts(as = "Option<f64>"))]
    pub frame_rate: Option<FrameRate>,
}

/// The tempo and the sound.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum BeatCommand {
    Tap,
    /// the beat starts now
    Resync,
    Scale { scale: TempoScale },
    Bpm { bpm: f64 },
    /// the tempo from the sound (true), or only from taps
    AutoTempo { on: bool },
    /// the sound inputs looked for again
    FindInputs,
    /// some of the sound's settings, kept in the show's state
    Sound(SoundSettings),
}

/// What a hardware control surface (the APC) shows: its device, the ME and bank it is on, the SEL scene, its faders.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SurfaceView {
    /// the connected device's port (None: none is connected)
    pub device: Option<String>,
    pub me: MeName,
    pub bank: BankId,
    /// the column of the bank (0..) and the slider of the SEL scene its first pads and fader have: 8 while Shift is held
    #[serde(rename = "firstColumn")]
    #[cfg_attr(feature = "ts", ts(rename = "firstColumn"))]
    pub first_column: u8,
    /// the SEL scene
    pub selected: Option<SceneId>,
    /// faders 1..9 (the last one the ME's brightness)
    pub faders: Vec<FaderView>,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct FaderView {
    pub label: String,
    /// the value it moves, 0..1 of its range
    pub value: f64,
    /// where the hardware fader is, 0..1 (None: not moved since it connected)
    pub hardware: Option<f64>,
    /// it moves the value (it reached it once)
    pub picked_up: bool,
}

impl FaderView {
    /// Where the fader is while it does not have its value yet.
    pub fn waits(&self) -> Option<f64> {
        self.hardware.filter(|_| !self.picked_up)
    }
}
