//! `Playlist`: the show's music player as it is kept: its playlist, the song it stands at, and how it plays. What plays at the
//! moment is not in it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use laterna_show_types::sound::SoundOutputId;

use super::sound_outputs::{SoundOutputs, SoundRole};

/// The show's folder with the sound files that were brought in for the music player.
pub const MUSIC_FOLDER: &str = "music";

/// A place in the playlist: the same file can be in it twice.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MusicSongId(pub u32);

/// A song of the playlist.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct MusicSong {
    pub id: MusicSongId,
    /// a file in the show's folder "music", or one of a linked folder (`linked_file`)
    pub file: String,
}

/// What happens when a song is over.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum AfterSong {
    /// the next one plays, after the last one the first
    #[default]
    KeepGoing,
    /// it stands at the start of the next one
    Stop,
}

/// JSON: `{"songs": [{"id": 1, "file": "set/a.mp3"}], "current": 1, "position": 12.5, "volume": 0.8, "afterSong":
/// "keepGoing", "matchLoudness": true, "outputs": [1, 2] | null}`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Playlist {
    songs: Vec<MusicSong>,
    /// the linked folder whose files the playlist is (None: put together by hand)
    folder: Option<String>,
    /// the song it plays or stands at (None: the playlist is empty)
    current: Option<MusicSongId>,
    /// seconds in that song
    position: f64,
    /// 0..1, as the slider stands
    volume: f64,
    after_song: AfterSong,
    match_loudness: bool,
    /// None: the show's first two
    outputs: Option<Vec<SoundOutputId>>,
}

impl Default for Playlist {
    fn default() -> Playlist {
        Playlist { songs: vec![], folder: None, current: None, position: 0.0, volume: 0.8, after_song: AfterSong::KeepGoing, match_loudness: true, outputs: None }
    }
}

impl Playlist {
    pub fn songs(&self) -> &[MusicSong] {
        &self.songs
    }

    pub fn folder(&self) -> Option<&str> {
        self.folder.as_deref()
    }

    pub fn find(&self, id: MusicSongId) -> Option<&MusicSong> {
        self.songs.iter().find(|song| song.id == id)
    }

    pub fn current(&self) -> Option<&MusicSong> {
        self.find(self.current?)
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    pub fn volume(&self) -> f64 {
        self.volume
    }

    pub fn after_song(&self) -> AfterSong {
        self.after_song
    }

    pub fn match_loudness(&self) -> bool {
        self.match_loudness
    }

    /// The outputs it is heard on, in the show's order: the show's, never a monitor.
    pub fn outputs(&self, all: &SoundOutputs) -> Vec<SoundOutputId> {
        let ids = all.of_role(SoundRole::Pa).map(|output| output.id);
        match &self.outputs {
            Some(chosen) => ids.filter(|id| chosen.contains(id)).collect(),
            None => ids.take(2).collect(),
        }
    }

    /// The songs from the one after `id` on, once round, `id` last. All of them if `id` is not there.
    pub fn after(&self, id: Option<MusicSongId>) -> impl Iterator<Item = &MusicSong> {
        let first = self.songs.iter().position(|song| Some(song.id) == id).map_or(0, |at| at + 1);
        self.songs[first..].iter().chain(&self.songs[..first])
    }

    /// With `files` at the end of the playlist, which is put together by hand from now on. An empty one stands at the first of them.
    pub fn with_files(self, files: impl IntoIterator<Item = String>) -> Playlist {
        Playlist { folder: None, ..self }.with_more(files)
    }

    /// The playlist is the linked folder `folder` with these `files`. Songs of it that were there stay in their order; of the
    /// others only `playing` stays.
    pub fn with_folder(mut self, folder: String, files: Vec<String>, playing: Option<MusicSongId>) -> Playlist {
        self.songs.retain(|song| Some(song.id) == playing || files.contains(&song.file));
        let there: BTreeSet<String> = self.songs.iter().map(|song| song.file.clone()).collect();
        let new: Vec<String> = files.into_iter().filter(|file| !there.contains(file)).collect();
        Playlist { folder: Some(folder), ..self }.with_more(new)
    }

    fn with_more(mut self, files: impl IntoIterator<Item = String>) -> Playlist {
        let free = self.songs.iter().map(|song| song.id.0).max().map_or(1, |last| last.saturating_add(1));
        self.songs.extend(files.into_iter().zip(free..).map(|(file, id)| MusicSong { id: MusicSongId(id), file }));
        self.cleaned()
    }

    /// Without the song `id` (the playlist is put together by hand then); if it stands there, at the next one from now on.
    pub fn without(self, id: MusicSongId) -> Playlist {
        let next = self.after(Some(id)).map(|song| song.id).find(|next| *next != id);
        let moved = if self.current == Some(id) { self.at(next, 0.0) } else { self };
        let songs = moved.songs.into_iter().filter(|song| song.id != id).collect();
        Playlist { songs, folder: None, ..moved }.cleaned()
    }

    /// The song `id` moved before the song `before` (None: to the end).
    pub fn with_moved(mut self, id: MusicSongId, before: Option<MusicSongId>) -> Playlist {
        let Some(from) = self.songs.iter().position(|song| song.id == id).filter(|_| before != Some(id)) else { return self };
        let song = self.songs.remove(from);
        let to = self.songs.iter().position(|song| Some(song.id) == before).unwrap_or(self.songs.len());
        self.songs.insert(to, song);
        self
    }

    /// At `position` seconds of the song `current`.
    pub fn at(self, current: Option<MusicSongId>, position: f64) -> Playlist {
        Playlist { current, position, ..self }.cleaned()
    }

    /// At the start of its first song.
    pub fn at_its_start(self) -> Playlist {
        let first = self.songs.first().map(|song| song.id);
        self.at(first, 0.0)
    }

    pub fn with_volume(self, volume: f64) -> Playlist {
        Playlist { volume, ..self }.cleaned()
    }

    pub fn with_after_song(self, after_song: AfterSong) -> Playlist {
        Playlist { after_song, ..self }
    }

    pub fn with_match_loudness(self, match_loudness: bool) -> Playlist {
        Playlist { match_loudness, ..self }
    }

    pub fn with_outputs(self, outputs: Vec<SoundOutputId>) -> Playlist {
        Playlist { outputs: Some(outputs), ..self }
    }

    /// Only what makes sense: every number once, a current song that is there, values within their ranges.
    pub(super) fn cleaned(mut self) -> Playlist {
        let mut ids = BTreeSet::new();
        self.songs.retain(|song| ids.insert(song.id));
        let current = self.current.filter(|id| ids.contains(id));
        let position = if current.is_some() && self.position.is_finite() { (self.position.max(0.0) * 1000.0).round() / 1000.0 } else { 0.0 };
        let volume = if self.volume.is_finite() { self.volume.clamp(0.0, 1.0) } else { Playlist::default().volume };
        Playlist { current: current.or(self.songs.first().map(|song| song.id)), position, volume, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three() -> Playlist {
        Playlist::default().with_files(["a.mp3", "b.mp3", "c.mp3"].map(String::from))
    }

    fn files(music: &Playlist) -> String {
        music.songs().iter().map(|song| song.file.trim_end_matches(".mp3")).collect()
    }

    const A: MusicSongId = MusicSongId(1);
    const B: MusicSongId = MusicSongId(2);
    const C: MusicSongId = MusicSongId(3);

    #[test]
    fn the_playlist_changes() {
        let music = three();
        assert_eq!(music.current().map(|song| song.id), Some(A), "it stands at the first");
        assert_eq!(files(&music.clone().with_moved(C, Some(A))), "cab");
        assert_eq!(files(&music.clone().with_moved(A, None)), "bca");
        assert_eq!(files(&music.clone().with_moved(B, Some(B))), "abc");
        assert_eq!(files(&music.clone().with_files(["a.mp3".into()])), "abca", "the same file twice");
        let round: Vec<_> = music.after(Some(B)).map(|song| song.id).collect();
        assert_eq!(round, [C, A, B]);
    }

    #[test]
    fn the_song_it_stands_at_is_removed() {
        let at_c = three().at(Some(C), 30.0);
        assert_eq!((at_c.clone().without(A).current, at_c.clone().without(A).position), (Some(C), 30.0));
        assert_eq!((at_c.clone().without(C).current, at_c.without(C).position), (Some(A), 0.0));
        let empty = three().without(A).without(B).without(C);
        assert_eq!((empty.current, empty.songs.len()), (None, 0));
    }

    #[test]
    fn a_folder_is_the_playlist() {
        let of = |names: &[&str]| names.iter().map(|name| format!("{name}.mp3")).collect::<Vec<_>>();
        let music = three().with_moved(C, Some(A)).with_folder("set".into(), of(&["a", "c", "d"]), None);
        assert_eq!((files(&music), music.folder(), music.find(A).is_some()), ("cad".into(), Some("set"), true));
        assert_eq!(files(&three().with_folder("set".into(), of(&["x", "y"]), Some(B))), "bxy", "the one that plays stays");
        assert_eq!(music.clone().with_files(of(&["e"])).folder(), None);
        assert_eq!(music.without(A).folder(), None);
    }

    #[test]
    fn heard_on() {
        let all = SoundOutputs::default();
        let (left, right) = (SoundOutputId(1), SoundOutputId(2));
        assert_eq!(three().outputs(&all), [left, right]);
        assert_eq!(three().with_outputs(vec![SoundOutputId(9), right]).outputs(&all), [right], "one that is gone is left out");
        assert_eq!(three().with_outputs(vec![]).outputs(&all), []);
    }

    #[test]
    fn a_file_written_by_hand() {
        let music: Playlist = serde_json::from_value(serde_json::json!({"songs": [{"id": 1, "file": "a"}, {"id": 1, "file": "b"}], "current": 7, "position": 50.0, "volume": 3.0})).unwrap();
        let music = music.cleaned();
        assert_eq!((files(&music), music.current, music.position, music.volume), ("a".into(), Some(A), 0.0, 1.0));
    }
}
