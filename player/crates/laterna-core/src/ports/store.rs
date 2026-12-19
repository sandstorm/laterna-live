//! The ports where a show is kept: `Store` for its state between runs (`testing::MemoryStore` keeps it in memory),
//! `ConfigStore` for its configuration (MEs, groups, routing, frame rate).

use laterna_algo_frametime::FrameRate;
use serde_json::{Map, Value};

use crate::show::config::{MeName, ShowConfig};
use crate::show::route::Route;
use crate::show::state::ShowState;

pub trait Store: Send + Sync {
    /// The state as last kept (nothing kept yet: the default).
    fn load(&self) -> Result<ShowState, String>;
    /// Keeps `state`. Returns at once: the writing happens elsewhere, later, never in the caller's frame.
    fn save(&self, state: &ShowState);
    /// Returns once everything given to `save` is kept (quitting).
    fn flush(&self) {}
}

/// The show's configuration: read once at the start; the routing, the frame rate and the MEs written back when they
/// change while it runs. Writing keeps everything else the configuration holds.
pub trait ConfigStore: Send + Sync {
    fn read(&self) -> Result<ShowConfig, String>;
    /// The MEs as configured, for a page that edits them: {"frameRate", "mes": [{"name", "dsks", "frameRate"}]}.
    fn mes(&self) -> Option<Value>;
    /// The routing from now on; `windows`: the MEs whose output window changes (null: none any more).
    fn save_routes(&self, routes: &[Route], windows: &Map<String, Value>) -> Result<(), String>;
    fn save_frame_rate(&self, frame_rate: FrameRate) -> Result<(), String>;
    /// The MEs from now on (as `mes` gives them, with all their settings); the renamed ones, (old, new).
    fn save_mes(&self, mes: &Value) -> Result<Vec<(MeName, MeName)>, String>;
    /// The configuration as it was before the last `save_mes`, back in place; false: there was none.
    fn take_back(&self) -> Result<bool, String>;
}

