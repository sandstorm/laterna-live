//! Beat and sound for the patches' values: the show's one tempo and its levels (`Beat`), and what a value that
//! follows them is at a moment (`follow_value`).

mod animation;
mod beat;
mod by_hand;
mod music_sound;

pub use animation::{animation_value, colors_now};
pub use beat::{Beat, MusicBeat, Now, Settings};
pub use music_sound::MusicSound;
