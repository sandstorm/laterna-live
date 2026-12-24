//! The timelines while the show runs, and their rules (`Timelines`): who may change one and when (on program it is locked),
//! where it is on the show clock (`Transport`), one music at a time. The caller brings the show clock's seconds and hands
//! what comes out to those that read it (`PlayingTimelines`).

mod playing;
mod timelines;
mod transport;

pub use playing::{PlayingTimeline, PlayingTimelines};
pub use timelines::{TimelineSearch, Timelines, SOUND_LEAD};
pub use transport::{Transport, FADE_OUT};
