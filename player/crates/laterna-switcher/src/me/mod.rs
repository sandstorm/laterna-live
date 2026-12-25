//! One ME on its own thread with its own GL context: PGM and PVW from the show's scenes, AUTO / CUT / FTB, its DSKs
//! (downstream keys), automix, its outputs (`crate::outputs`). Every tick of the show clock (`pacing`) it takes the newest frame of each source it
//! shows, mixes and keys them, composes each output's feed and presents it (`frame_loop`), then copies the program
//! and the preview into the multiview's ring of tiles (`multiview_tiles`) and publishes its `MeView` (`view`). What fails
//! takes only itself down: an output, a crash in a frame (`health`). How a transition, a DSK and automix go on
//! in time is laterna-show-mixing's.

mod act;
mod compose;
mod drop_cause;
mod dsks;
mod feeds;
mod frame_loop;
mod handle;
mod health;
mod loading;
mod me;
mod keep_colors;
mod me_automix;
mod multiview_tiles;
mod pacing;
mod present;
mod program;
mod restart_copy;
#[cfg(test)]
pub(crate) mod tests;
mod timeline_keys;
mod view;
mod warnings;

pub use handle::{start, Cmd, MeHandle, MeReads, MeSettings};
