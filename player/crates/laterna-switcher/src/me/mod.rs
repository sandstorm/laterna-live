//! One ME on its own thread: PGM and PVW from the show's scenes (sources shared between MEs: `sources`), AUTO / CUT /
//! FTB, its key layers, automix, its outputs (routed ones and the output window) and its own GL context.
//! Every scene renders on a thread of its own (`source`): loading one never stalls the program; the ME mixes the
//! newest frames and presents them. The show clock (`clock`) paces the MEs together: the master ME advances it, the
//! others render at each tick.
//! The context shares textures with the multiview's: every frame the ME copies the program and the preview into a
//! ring of textures and publishes it (`Frames`); the multiview reads the newest. They have the multiview's tile size
//! (at most TILE_W wide), not the ME's: less to write and to read each frame.
//!
//! What fails takes only itself down: a scene that crashes keeps its last frame on air (`source`), an output that
//! fails is closed while the ME goes on at the same frame rate and is opened again as its `OutputError` says
//! (outputs.rs), a crash in the ME's own frame costs that frame (health.rs). `MeView::warnings` lists all of it.
//!
//! The parts, each in its file: pacing (the show clock's tick, the frame rate, the display's refreshes), program (PGM,
//! PVW, AUTO / CUT / FTB, loading), keys (the key layers), feeds (what each output gets, composed), outputs (the
//! routed outputs and the output window), health (crashes, drops and their cause, stage times), automix.
//!
//! Here: `handle` (the thread started, `MeHandle`, `Cmd`), `me` (its state, made and closed), `frame_loop`,
//! `compose`, `view`, `frames` (the multiview's ring of tiles).

mod act;
mod automix;
mod compose;
mod feeds;
mod frame_loop;
mod frames;
mod handle;
mod health;
mod key_state;
mod keys;
mod loading;
mod me;
mod outputs;
mod pacing;
mod program;
mod restart_copy;
#[cfg(test)]
pub(crate) mod tests;
mod transition;
mod view;

pub use frames::{Frames, TILE_W};
pub use handle::{start, Cmd, MeHandle, MeSettings};
pub use outputs::{apply_routes, retry_outputs, OutSurface, RoutePhase};
pub use pacing::refreshes;
