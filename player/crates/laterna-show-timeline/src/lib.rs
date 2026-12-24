//! Everything about timelines: what one is (`timeline`), how it is changed (`edit`), how the rest of the show meets it
//! (`api`), and all of them while the show runs, with their rules (`running`); `testing`: a `TimelineStore` in memory.

mod api;
mod edit;
mod running;
pub mod testing;
mod timeline;

pub use api::{TimelineCommand, TimelineStore, TimelineView};
pub use edit::TimelineEdit;
pub use running::{PlayingTimeline, PlayingTimelines, TimelineSearch, Timelines, Transport, FADE_OUT, SOUND_LEAD};
pub use timeline::{is_song, BeatGrid, Clip, ClipId, ClipLook, Ease, Keyframe, Keyframes, Pin, Shown, Song, SongId, SongPart, Timeline, Track, TrackTarget};

/// The README's examples run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
