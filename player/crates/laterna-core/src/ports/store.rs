//! The ports where a show is kept: `Store` for its state between runs (`testing::MemoryStore` keeps it in memory),
//! `ConfigStore` for its configuration (MEs, groups, routing, frame rate).

use laterna_algo_frametime::FrameRate;

use crate::show::routing::me_edit::MeEdit;
use laterna_show_types::ids::MeName;
use crate::show::config::{NewGroup, ShowConfig, ShowMes};
use crate::show::routing::route::Route;
use crate::show::routing::surface::Surface;
use crate::show::state::ShowState;

pub trait Store: Send + Sync {
    /// The state as last kept (nothing kept yet: the default).
    fn load(&self) -> Result<ShowState, String>;
    /// Keeps `state`. Returns at once: the writing happens elsewhere, later, never in the caller's frame.
    fn save(&self, state: &ShowState);
    /// Returns once everything given to `save` is kept (quitting).
    fn flush(&self) {}
}

/// The show's configuration: read once at the start; the routing, the frame rate, the MEs and the groups written back when they
/// change while it runs. Writing keeps everything else the configuration holds.
pub trait ConfigStore: Send + Sync {
    fn read(&self) -> Result<ShowConfig, String>;
    /// The MEs as configured, for a page that edits them (`None`: they cannot be read).
    fn mes(&self) -> Option<ShowMes>;
    /// The routing from now on, all outputs and the surfaces they are on.
    fn save_routes(&self, routes: &[Route], surfaces: &[Surface]) -> Result<(), String>;
    /// The routing (with its surfaces), the frame rate and the MEs (None: as they are) the show, or an ME, starts again with; the renamed MEs, (old,
    /// new). Err: the show would not start with them, and nothing is written.
    fn save_for_restart(&self, routes: &[Route], surfaces: &[Surface], frame_rate: Option<FrameRate>, mes: Option<&[MeEdit]>) -> Result<Vec<(MeName, MeName)>, String>;
    /// One more folder of scenes. Err: the show would not start with it, and nothing is written.
    fn add_group(&self, group: &NewGroup) -> Result<(), String>;
    /// The configuration as it was before the last `add_group` or `save_for_restart`, back in place; false:
    /// there was none.
    fn take_back(&self) -> Result<bool, String>;
}

