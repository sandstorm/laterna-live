//! The music player playing a song, for what follows it.

use std::sync::Arc;

use laterna_base_media::audio::SoundFile;
use laterna_core::api::song_view::{SongFacts, SongFileState, SongOwner, SongTempo};
use laterna_core::show::published::Published;
use laterna_show_music::{MusicRun, MusicSongId, PlayingMusic};
use laterna_show_types::time::ShowSeconds;

use crate::playing::beat::MusicBeat;
use crate::playing::songs::{SongLevels, SongPlace, Songs};

/// A song of ten seconds at 120 bpm plays from `origin` on.
pub fn playing(origin: ShowSeconds) -> (MusicBeat, Published<PlayingMusic>) {
    let songs = Arc::new(Songs::default());
    songs.set_files([(SongOwner::Music, SongPlace::beside("/music/a.wav".into()).into_iter().collect())]);
    let key = (SongOwner::Music, "a.wav".to_string());
    // (left 0.5, right 0, and a click)
    let sound = Arc::new(SoundFile::new(8000.0, 3, [0.5, 0.0, 1.0].repeat(80000)));
    let was = songs.files()[&key].clone();
    songs.change(&key, &was, |file| {
        file.levels = Some(Arc::new(SongLevels::of(&sound, 0.01, 0.2)));
        file.state = SongFileState::Ready(SongFacts { seconds: 10.0, channels: 3, tempo: SongTempo::Found { bpm: 120.0, first: 0.0 }, loudness: None, peaks: Arc::default() });
        file.sound = Some(sound.clone());
    });
    let live = Published::new(PlayingMusic { runs: vec![run(1, origin)], soon: vec![] });
    (MusicBeat { clock: Default::default(), music: live.reader(), songs }, live)
}

pub fn run(song: u32, origin: ShowSeconds) -> MusicRun {
    MusicRun { song: MusicSongId(song), file: "a.wav".into(), origin, from: 0.0, seconds: 10.0, fades_in: false, leaves: None }
}
