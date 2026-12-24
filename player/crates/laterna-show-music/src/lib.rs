//! Everything about the show's one music player: what is kept of it and where it is heard (`playlist`), how the rest of the
//! show meets it (`api`), and the player while the show runs, with its rules (`running`).

mod api;
mod playlist;
mod running;

pub use api::{MusicCommand, MusicFile, MusicFiles, MusicTransport, MusicView};
pub use playlist::{AfterSong, MusicSong, MusicSongId, Playlist, SoundOutput, SoundOutputs, SoundRole, MUSIC_FOLDER};
pub use running::{Leaves, Music, MusicRun, PlayingMusic, CROSSFADE};

/// The README's examples run as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
