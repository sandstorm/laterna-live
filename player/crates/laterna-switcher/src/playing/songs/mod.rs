//! The songs of the show's timelines and of its music player: their sound files (`Songs`, read by the `loader`), what is heard in them at any
//! moment (`SongLevels`), and from both the beat and the sound at a timeline's position (`Songs::now`, `Songs::music_now`):
//! the same every time, playing or not.

mod levels;
pub(crate) mod loader;
mod songs;

pub use levels::SongLevels;
#[cfg(test)]
pub(crate) use songs::SongFile;
pub use songs::{SongPlace, Songs};
