//! `SettingsCommand`: what an operator sets of the show itself, kept in its `State`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::show::state::{Arrangement, SceneLook};
use laterna_show_music::SoundOutputs;
use laterna_show_types::ids::SceneId;

/// What an operator sets of the show itself (`State::command`), in effect at once and kept.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SettingsCommand {
    /// the grid's layout (order, buttons, banks)
    SetArrangement { arrangement: Arrangement },
    /// how a scene is set up (role, name, restart on take, frame rate cap, render scale)
    SetLook { scene: SceneId, look: SceneLook },
    /// the SEL scene, whose controls a SEL strip and faders show
    Select { scene: Option<SceneId> },
    /// where songs are heard from now on
    SetSoundOutputs { outputs: SoundOutputs },
    /// the timelines and the music player may use the sound files in this folder (a whole path that was looked at). It has no
    /// JSON: a page cannot name a folder that nobody looked at
    #[serde(skip)]
    LinkSongFolder { folder: PathBuf },
    /// the linked folder of sound files called `name` is no longer one; its files stay on the disk
    UnlinkSongFolder { name: String },
}
