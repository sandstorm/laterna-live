//! A source: what renders a scene, on its own thread with its own GL context in the MEs' share group, so that
//! loading or rendering a heavy scene stalls only that thread. The MEs `tick` their sources with the show clock; a
//! source renders one frame per tick (skipping ticks it is too slow for), however many MEs of one size use it
//! (`registry`), into a `FrameRing` (`frames`) the MEs read the newest frame of. An ME waits a moment for the frames on air it just asked for (`fresh_frames`), so that the
//! picture is no frame behind the sound; for a source too slow for that it takes the frame before.
//! `source_thread` is the MEs' handle, `link` what it shares with its `thread` (and `renderer`, `copy_out`; `rehearsal`: a scene's first draw, where no ME waits for it). `track` is a timeline's track as a source.

mod catch;
mod copy_out;
mod fresh_frames;
mod link;
mod orphans;
mod registry;
mod rehearsal;
mod renderer;
mod shader_watch;
mod source_thread;
#[cfg(test)]
mod tests;
mod thread;
mod track;
#[cfg(test)]
mod track_tests;

pub use catch::catch;
pub use fresh_frames::FreshFrames;
pub use link::{Animations, Status, AUDIO};
pub use orphans::join_orphans;
pub use registry::{SourceRegistry, SourceRequest};
pub use source_thread::{SourceSpec, SourceThread};
pub use shader_watch::ShaderWatch;
pub use track::{TrackLoader, TrackReads};
