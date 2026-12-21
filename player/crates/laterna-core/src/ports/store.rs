//! The ports where a show is kept: `Store` for its state between runs (`testing::MemoryStore` keeps it in memory),
//! `TimelineStore` for its timelines (`testing::MemoryTimelines`), `ConfigStore` for its configuration (MEs, groups, routing, frame rate).

use std::path::{Path, PathBuf};

use laterna_algo_frametime::FrameRate;
use serde_json::Value;

use crate::show::config::{GroupEdit, MeName, ShowConfig, ShowMes};
use crate::show::route::Route;
use crate::show::state::ShowState;
use crate::show::timeline::Timeline;

pub trait Store: Send + Sync {
    /// The state as last kept (nothing kept yet: the default).
    fn load(&self) -> Result<ShowState, String>;
    /// Keeps `state`. Returns at once: the writing happens elsewhere, later, never in the caller's frame.
    fn save(&self, state: &ShowState);
    /// Returns once everything given to `save` is kept (quitting).
    fn flush(&self) {}
}

/// The show's timelines, each in the file its scene shows (`Scene::file`).
pub trait TimelineStore: Send + Sync {
    fn load(&self, file: &Path) -> Result<Timeline, String>;
    /// An empty timeline as `file`, written when this returns, in a folder of its own that is not there yet.
    fn create(&self, file: &Path) -> Result<(), String>;
    /// Keeps `timeline` as `file`. Returns at once, as `Store::save` does.
    fn save(&self, file: &Path, timeline: &Timeline);
    /// The sound files beside `file`, by name: its songs name one of them.
    fn songs(&self, file: &Path) -> Vec<PathBuf>;
    /// The sound file at `below` in the linked `folder` (None: it is not there, or not in the folder).
    fn linked_song(&self, folder: &Path, below: &str) -> Option<PathBuf>;
    /// Returns once everything given to `save` is kept (quitting).
    fn flush(&self) {}
}

/// The show's configuration: read once at the start; the routing, the frame rate, the MEs and the groups written back when they
/// change while it runs. Writing keeps everything else the configuration holds.
pub trait ConfigStore: Send + Sync {
    fn read(&self) -> Result<ShowConfig, String>;
    /// The MEs as configured, for a page that edits them (`None`: they cannot be read).
    fn mes(&self) -> Option<ShowMes>;
    /// The routing from now on, all outputs.
    fn save_routes(&self, routes: &[Route]) -> Result<(), String>;
    /// The routing and the frame rate (None: as it is) the show starts again with; refused if it could not.
    fn save_for_restart(&self, routes: &[Route], frame_rate: Option<FrameRate>) -> Result<(), String>;
    /// The MEs from now on (as `mes` gives them, with all their settings); the renamed ones, (old, new).
    fn save_mes(&self, mes: &Value) -> Result<Vec<(MeName, MeName)>, String>;
    /// The groups with `edit` from now on. Err: the show would not start with them, and nothing is written.
    fn save_groups(&self, edit: &GroupEdit) -> Result<(), String>;
    /// The configuration as it was before the last `save_mes`, `save_groups` or `save_for_restart`, back in place; false:
    /// there was none.
    fn take_back(&self) -> Result<bool, String>;
}

