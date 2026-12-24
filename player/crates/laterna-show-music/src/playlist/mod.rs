//! What is kept of the music player (`Playlist`: its songs, where it stands, how it plays), and the `SoundOutputs` the show's
//! songs are heard on.

#[allow(clippy::module_inception)]
mod playlist;
mod sound_outputs;

pub use playlist::{AfterSong, MusicSong, MusicSongId, Playlist, MUSIC_FOLDER};
pub use sound_outputs::{SoundOutput, SoundOutputs, SoundRole};
