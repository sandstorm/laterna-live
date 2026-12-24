//! The linked folders with sound files (GET /api/song-folders): looked at only when somebody chooses from them, for they can
//! hold thousands.

use laterna_core::api::snapshot::Snapshot;
use laterna_show_types::sound::linked_file;
use serde::Serialize;
use ts_rs::TS;

use crate::show_folder::ShowFolder;

/// A linked folder.
#[derive(Serialize, TS)]
pub struct SongFolder {
    /// songs name its files `<name>/<path in there>`
    pub name: String,
    pub path: String,
    /// the sound files, their paths in the folder; null: the folder is not there
    pub files: Option<Vec<String>>,
    /// the timelines with songs from it, by name; `MUSIC` for the music player
    pub used: Vec<String>,
}

/// The music player among those that use a folder.
const MUSIC: &str = "the playlist";

pub fn song_folders(snapshot: &Snapshot, disk: &dyn ShowFolder) -> Vec<SongFolder> {
    let uses = |scene: &str, name: &str| {
        let timeline = snapshot.timelines.iter().find(|view| view.scene.as_str() == scene);
        timeline.is_some_and(|view| view.timeline.songs.iter().filter_map(|song| linked_file(&song.file)).any(|(folder, _)| folder == name))
    };
    let in_playlist = |name: &str| snapshot.state.music().songs().iter().filter_map(|song| linked_file(&song.file)).any(|(folder, _)| folder == name);
    let folder = |(name, path): (&str, &std::path::Path)| SongFolder {
        name: name.to_string(),
        path: path.display().to_string(),
        files: disk.sound_files(path),
        used: snapshot.scenes.iter().filter(|scene| uses(scene.id.as_str(), name)).map(|scene| scene.name.clone()).chain(in_playlist(name).then(|| MUSIC.to_string())).collect(),
    };
    snapshot.state.song_folders().iter().map(folder).collect()
}
