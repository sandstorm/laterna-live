//! The show's one music player.

use serde::{Deserialize, Serialize};

use laterna_show_types::sound::SoundOutputId;
use crate::show::state::{AfterSong, MusicSongId};

/// The show's one music player, independent of what the MEs show. One music at a time: it and the timelines with songs fade
/// each other out.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MusicCommand {
    /// from where it stands; not while a timeline that is on air plays its songs
    PlayMusic,
    /// stands where it is
    PauseMusic,
    /// it gets quieter for some seconds, then it stands
    FadeOutMusic,
    /// the next song crossfades over the one that plays; if none does, it starts
    NextSong,
    /// while music plays, the song comes next; else it starts
    ChooseSong { song: MusicSongId },
    /// to `at` seconds of the song, playing or standing as before
    SeekMusic { at: f64 },
    /// sound files (`MusicSong::file`) at the end of the playlist
    AddSongs { files: Vec<String> },
    /// the playlist is the linked folder `folder` from now on: its sound `files` (`MusicSong::file`), whichever there are now
    PlayFolder { folder: String, files: Vec<String> },
    /// out of the playlist (its file stays); not the one that plays
    DropSong { song: MusicSongId },
    /// before the song `before` (None: to the end)
    MoveSong { song: MusicSongId, before: Option<MusicSongId> },
    /// 0..1
    SetMusicVolume { volume: f64 },
    SetAfterSong { after: AfterSong },
    /// songs are played louder or quieter, so that all are about as loud; the files stay as they are
    MatchLoudness { on: bool },
    /// the show's sound outputs it is heard on
    SetMusicOutputs { outputs: Vec<SoundOutputId> },
}
