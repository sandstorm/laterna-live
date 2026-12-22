//! A timeline: songs one after the other, and tracks of clips that say which scene an ME (or one of its downstream
//! keys) shows when. A clip is a scene with a preset, from here to there; it follows its preset, except for what it sets
//! itself: values, and keyframes that move them. The presets are the timeline's own: storing one of the scene's changes no
//! timeline. Two clips that follow each other can dissolve into one another (`Clip::dissolve`). Only data, its edits (`TimelineEdit`) and what it means at a moment (`Track::at`, `Timeline::look`,
//! `BeatGrid::beat`): who plays it keeps the position. It has no end: after the last clip it goes on, empty.

mod beat_grid;
mod clip;
mod edit;
mod keyframes;
mod song;
mod timeline;
mod track;

pub use beat_grid::{BeatGrid, Pin};
pub use clip::{Clip, ClipId, ClipLook};
pub use edit::TimelineEdit;
pub use keyframes::{Ease, Keyframe, Keyframes};
pub use song::{is_song, Song, SongId, SongPart};
pub use timeline::Timeline;
pub use track::{Shown, Track, TrackTarget};

/// A moment of the timeline that can be one: not before its start, a number.
fn is_moment(seconds: f64) -> bool {
    seconds.is_finite() && seconds >= 0.0
}

/// A length that can be one: longer than nothing.
fn is_length(seconds: f64) -> bool {
    seconds.is_finite() && seconds > 0.0
}
