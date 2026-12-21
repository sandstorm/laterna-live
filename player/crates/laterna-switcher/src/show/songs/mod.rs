//! The songs of the show's timelines: their sound files (`Songs`, read by the `loader`), what is heard in them at any
//! moment (`SongLevels`), and from both the beat and the sound at a timeline's position (`Songs::now`): the same every
//! time, playing or not.

mod levels;
pub(crate) mod loader;
mod songs;

pub use levels::SongLevels;
pub use songs::{SongPlace, Songs};
