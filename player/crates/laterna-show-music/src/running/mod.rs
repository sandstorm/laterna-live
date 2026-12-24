//! The music player while the show runs: `Music` with its rules, and `PlayingMusic`, what the threads that play it read.

mod music;
mod playing;

pub use music::Music;
pub use playing::{Leaves, MusicRun, PlayingMusic, CROSSFADE};
