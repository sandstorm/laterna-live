//! The music player: its playlist with what is known of each file, what plays, how it plays.

use laterna_show_types::time::ShowSeconds;
use laterna_show_types::ids::SceneId;
use laterna_core::api::music_view::MusicTransport;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::api::song_view::{SongFileState, SongOwner};
use laterna_show_types::sound::SoundOutputId;
use laterna_core::show::state::{AfterSong, MusicSong as Song, MusicSongId};
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MusicPart {
    pub songs: Vec<MusicSong>,
    /// the linked folder that is the playlist; null: put together by hand
    pub folder: Option<String>,
    /// the song that plays, or that it stands at
    pub current: Option<MusicSongId>,
    /// the song after it
    pub next: Option<MusicSongId>,
    pub state: MusicState,
    /// seconds in the current song when this was sent; while music plays the page counts on from there
    pub position: f64,
    /// 0..1
    pub volume: f64,
    pub after_song: AfterSong,
    /// songs are played as loud as each other
    pub match_loudness: bool,
    /// the show's sound outputs it is heard on
    pub outputs: Vec<SoundOutputId>,
    /// the timeline on air whose songs play: the player does not start
    pub held_by: Option<SceneId>,
    /// the show clock's second at which the current song's file began
    #[serde(skip)]
    origin: Option<ShowSeconds>,
}

#[derive(Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MusicState {
    Stopped,
    /// the song is still read
    Starting,
    Playing,
    FadingOut,
}

/// A song of the playlist.
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MusicSong {
    pub id: MusicSongId,
    /// its name in the show's folder "music"; `<folder>/<path in there>`: in a linked one
    pub file: String,
    /// why it cannot be played
    pub error: Option<String>,
    /// null: it is not read yet
    pub seconds: Option<f64>,
    /// the dB that bring it to the loudness of the others; null: not known
    pub gain: Option<f64>,
}

impl MusicPart {
    /// What it is compared by: that a song plays on is no change.
    pub(super) fn without_time(&self) -> impl Serialize {
        let position = if self.origin.is_some() { 0.0 } else { self.position };
        (MusicPart { position, ..self.clone() }, self.origin.map(ShowSeconds::as_f64))
    }
}

pub(super) fn music(snapshot: &Snapshot) -> MusicPart {
    let (music, now) = (snapshot.state.music(), &snapshot.music);
    let (state, origin) = match now.transport {
        MusicTransport::Stopped => (MusicState::Stopped, None),
        MusicTransport::Starting => (MusicState::Starting, None),
        MusicTransport::Playing { origin } => (MusicState::Playing, Some(origin)),
        MusicTransport::FadingOut { origin } => (MusicState::FadingOut, Some(origin)),
    };
    MusicPart {
        songs: music.songs().iter().map(|song| self::song(snapshot, song)).collect(),
        folder: music.folder().map(String::from),
        current: music.current().map(|song| song.id),
        next: now.next,
        state,
        position: now.position,
        volume: music.volume(),
        after_song: music.after_song(),
        match_loudness: music.match_loudness(),
        outputs: music.outputs(&snapshot.state.sound()),
        held_by: now.held_by.clone(),
        origin,
    }
}

fn song(snapshot: &Snapshot, song: &Song) -> MusicSong {
    let unread = MusicSong { id: song.id, file: song.file.clone(), error: None, seconds: None, gain: None };
    let view = snapshot.songs.iter().find(|view| view.owner == SongOwner::Music && view.file == song.file);
    match view.map(|view| &view.state) {
        Some(SongFileState::Failed(error)) => MusicSong { error: Some(error.clone()), ..unread },
        Some(SongFileState::Ready(facts)) => MusicSong { seconds: Some(facts.seconds), gain: facts.loudness.map(|loudness| (loudness.match_gain() * 10.0).round() / 10.0), ..unread },
        Some(SongFileState::Waiting) | None => unread,
    }
}
