//! A source: what renders a scene (a column of the grid), on its own thread (`thread`, `renderer`) with its own GL context (in the
//! MEs' share group). Loading a scene (JSON, ops, shaders, images, fonts) and rendering a heavy one then stall only this
//! thread: the ME keeps mixing and presenting the program at its pace, with the newest frame each source has.
//!
//! The MEs `tick` their sources with the show clock's tick; a source renders one frame per tick (skipping ticks
//! it is too slow for), however many MEs use it (`registry` shares one source between MEs of the same size), into
//! a ring of four shared textures and publishes it (`frame_ring`: GPU fences, no CPU waits), like the ME does for
//! the multiview. Each ME reads the newest one (`acquire` .. `release` around its frame, as its own reader): one frame of
//! latency, no waiting.
//!
//! A scene can be capped (the show's state, per scene): it renders at most `fps` frames a second,
//! e.g. a slow background at 2. Between its renders it either holds the last frame or, with `blend`, crossfades
//! from the previous render to the newest over the interval (one interval behind, smooth for slow pictures): a
//! cheap blend per tick instead of the whole scene. Each second the source sums up its cost (time per frame and its CPU part,
//! frames rendered) for control surfaces.
//!
//! A scene that crashes (a panic in its source) takes only itself down: its status is Failed, its last frame stays for
//! the MEs that show it, and loading the scene again makes a new source. Not caught: a stack overflow, a crash in
//! the GL driver or a decoder.
//!
//! A scene that hangs: a source loaded live (`laterna_source::Env`) ends endless loops itself. A thread stuck anywhere
//! else (a video, the GL driver) cannot be ended: `stuck` says so, its last frame stays, and cueing the scene again
//! loads a new copy. With serialized GL it can hold the GL turn, and then all MEs wait for it.
//!
//! Dropping the last handle ends the thread without waiting for it (it frees its GL objects and needs GL turns
//! for that); `join_orphans` waits for those at the end (not for a stuck one).
//!
//! Here: `source_thread` (the handle), `link` (what it shares with its thread), `thread` and `renderer` (the thread's
//! side), `frame_ring`, `registry` (sources shared between MEs), `orphans`.

mod catch;
mod copy_out;
pub mod frame_ring;
mod link;
mod orphans;
pub mod registry;
mod renderer;
mod source_thread;
#[cfg(test)]
mod tests;
mod thread;

pub use catch::catch;
pub use link::{Follows, Status, AUDIO};
pub use orphans::join_orphans;
pub use source_thread::{SourceSpec, SourceThread};
