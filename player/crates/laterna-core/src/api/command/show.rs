//! The show as a whole.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use super::beat::BeatCommand;

use crate::api::answer::RequestId;
use crate::show::config::NewGroup;
use laterna_show_types::ids::{BankId, MeId, SceneId};
use crate::show::settings::{EditorReload, ShowMode};
use laterna_show_types::sound::SoundOutputId;
use crate::show::state::{Arrangement, SceneLook};
use laterna_show_music::SoundOutputs;

/// The show as a whole.
#[derive(PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ShowCommand {
    /// the show's folders looked at again
    Rescan,
    /// an empty timeline as a scene (answer: `Answers::timeline`)
    #[serde(skip)]
    NewTimeline { id: RequestId, timeline: NewTimeline },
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
    /// the ME controllers act on
    ActiveMe { me: MeId },
    /// the bank (`banks`) an ME shows on controllers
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
    /// the installation can be changed from now on, or no longer (on every controller)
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

/// An empty timeline to be made: a scene `name` of the group `group`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewTimeline {
    pub group: String,
    pub name: String,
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
