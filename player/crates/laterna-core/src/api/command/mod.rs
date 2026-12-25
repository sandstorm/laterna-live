//! What a controller asks of the running show: one `Command` type for every one of them (a page, hardware, a
//! keyboard, a script), as Rust values or as JSON (`command_json`); what only the show's own parts send is an
//! `InternalCommand`. A scene is always named by its id (`SceneId`), never by its place in the catalog, which a
//! rescan changes. What only a window shell does (quit, capture the multiview, a keyboard cursor) is not a command.
//!
//! One file per target: `scene`, `output`, `show`, `beat`; `controller`: what a hardware one shows of itself. An ME's
//! (`MeCommand`), a timeline's and the music player's come from the crates of these concepts.

mod beat;
mod controller;
mod output;
mod scene;
mod show;

use laterna_source::ParamValue;

use laterna_show_mixing::MeCommand;
use laterna_show_music::MusicCommand;
use laterna_show_timeline::TimelineCommand;
use laterna_show_types::ids::{ControlName, MeId, SceneId};
use crate::show::routing::output_window::WindowId;
use crate::show::state::SettingsCommand;

pub use beat::{BeatCommand, TempoScale};
pub use controller::{ControllerView, FaderView};
pub use output::{DELAY_TEST_FLASHES, IdentifyRequest, NewRouting, OutputCommand, RouteAnswer, RouteRequest, RoutingRevision, WizardRequest};
pub use scene::SceneCommand;
pub use show::{EDITED_FOR, EditedView, NewTimeline, ShowCommand};

/// What a controller asks of the show. Its JSON names the target first, then what to do (`"do"`) and its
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

/// What only the show's own parts send: the windows' reports, what a hardware controller shows, a scene saved or
/// edited in the editor. There is no JSON for it: a page cannot send one.
#[derive(PartialEq, Debug)]
pub enum InternalCommand {
    /// the operator closed this window (its close button)
    WindowClosed(WindowId),
    /// the displays connected now, in the order `DisplayId` counts them
    Displays(Vec<String>),
    /// what a hardware controller shows (the multiview shows it too)
    Controller(ControllerView),
    /// a sound file came into a timeline's folder or the music player's
    SongAdded,
    /// a scene was saved (the editor): reloaded where it runs
    SceneSaved(SceneId),
    /// a source parameter of the scene set live in the running copies, not kept (the editor: "port/<op>/<port>")
    Live { scene: SceneId, param: ControlName, value: ParamValue },
    /// what the Speed Editor reports now (`SpeedEditorInput::device` None: it is gone)
    SpeedEditor(crate::api::speed_editor::SpeedEditorInput),
    /// how far the render started from Setup is (None: there is none)
    RenderJob(Option<crate::api::render_job::RenderJobView>),
}

impl Command {
    /// Whether it changes the installation, puts test images on air or a test sound on the loudspeakers: refused while the show is in `ShowMode::Show`.
    /// What plays the show, sets up scenes and helps when an output fails is always there. Sound files (a linked
    /// folder; an upload comes over HTTP and as an `InternalCommand`, not here) are content of the timelines and the music player, set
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
                ShowCommand::AddGroup { .. } | ShowCommand::Settings(SettingsCommand::SetSoundOutputs { .. }) | ShowCommand::TestSound { .. } => true,
                ShowCommand::Rescan | ShowCommand::NewTimeline { .. } => false,
                ShowCommand::Settings(SettingsCommand::SetArrangement { .. } | SettingsCommand::SetLook { .. } | SettingsCommand::Select { .. }) => false,
                ShowCommand::Settings(SettingsCommand::LinkSongFolder { .. } | SettingsCommand::UnlinkSongFolder { .. }) => false,
                ShowCommand::Beat(_) | ShowCommand::ActiveMe { .. } | ShowCommand::Bank { .. } => false,
                ShowCommand::SpeedEditorLights { .. } | ShowCommand::SetEditorReload { .. } | ShowCommand::SetMode { .. } | ShowCommand::FindSoundDevices | ShowCommand::EditTimeline { .. } | ShowCommand::CloseTimeline { .. } => false,
            },
        }
    }
}

/// What a `SwitcherHandle` carries: a controller's command, or one of the show's own parts'.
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
