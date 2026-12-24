//! What the music player does at the moment, as controllers see it. Its playlist and settings are in the show's state
//! (`Playlist`), what is known of its files in the snapshot's songs.

use laterna_show_types::ids::SceneId;
use laterna_show_types::time::ShowSeconds;
use crate::show::state::MusicSongId;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct MusicView {
    pub transport: MusicTransport,
    /// seconds in the current song
    pub position: f64,
    /// what plays after the current one, or when "next" is pressed (None: nothing can)
    pub next: Option<MusicSongId>,
    /// the timeline on air that plays its songs: until it stops, the player does not start
    pub held_by: Option<SceneId>,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum MusicTransport {
    #[default]
    Stopped,
    /// it plays as soon as the song is read
    Starting,
    /// `origin`: the show clock's second at which the song's file began (another one: it was moved, or another song plays)
    Playing { origin: ShowSeconds },
    FadingOut { origin: ShowSeconds },
}
