//! The engine that plays a `laterna_core` show: the show `clock`, a thread per scene's `source`, a thread per `me`
//! that mixes, keys and sends its feeds to `outputs`, one that draws the `multiview` and sends it to others, and the
//! `switcher`'s thread that carries out every `Command` and publishes the `Snapshot`. `controls`: the scenes' control values;
//! `playing`: what plays in time (the beat, the timelines, the music player, their songs);
//! `sound`: the songs, heard; `frames`: frames handed from thread to thread; `render`: the mixer, the multiview's
//! picture, GPU timers, the test picture; `testing`: test sources, a show of them, recording outputs.
//!
//! A module uses only modules before it in this order (its tests aside), so there is no circle:
//! `clock`, `timing`, `frames` < `playing` < `render` < `source` < `sound` < `controls` < `outputs` < `me` < `multiview` < `switcher`.
//! What the binary uses is public here; `frames`, `me`, `multiview`, `outputs`, `render` and `timing` are not.

pub mod clock;
pub mod controls;
mod frames;
mod me;
mod multiview;
mod outputs;
pub mod playing;
mod render;
pub mod sound;
pub mod source;
pub mod switcher;
pub mod testing;
mod timing;

pub use multiview::Captured;
pub use outputs::PresentedWindow;
pub use switcher::Switcher;
