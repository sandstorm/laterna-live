//! One ME on its own thread with its own GL context: PGM and PVW from the show's scenes, AUTO / CUT / FTB, its DSKs
//! (downstream keys), automix, its outputs. Every tick of the show clock (`pacing`) it takes the newest frame of each source it
//! shows, mixes and keys them, composes each output's feed and presents it (`frame_loop`), then copies the program
//! and the preview into the multiview's ring of tiles (`multiview_tiles`) and publishes its `MeView` (`view`). What fails
//! takes only itself down: an output (`outputs`), a crash in a frame (`health`).

mod act;
mod automix;
mod compose;
mod drop_cause;
mod dsk_state;
mod dsks;
mod feeds;
mod frame_loop;
mod frames;
mod handle;
mod health;
mod loading;
mod me;
mod keep_colors;
mod me_automix;
mod multiview_tiles;
mod outputs;
mod pacing;
mod program;
mod restart_copy;
#[cfg(test)]
pub(crate) mod tests;
mod timeline_keys;
mod transition;
mod view;
mod warnings;

pub use frames::{Frames, TILE_W};
pub use handle::{start, Cmd, MeHandle, MeSettings};
pub use outputs::{apply_routes, retry_outputs, OutSurface, RoutePhase};
pub use pacing::refreshes;
