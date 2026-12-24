//! `Song`: a sound file on the timeline, with its beats and its parts.

use std::path::Path;

use serde::{Deserialize, Serialize};

use laterna_show_types::sound::ChannelOutputs;
use super::beat_grid::BeatGrid;
use super::{is_length, is_moment};

/// A song's number, its own within the timeline.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SongId(pub u32);

/// A sound file from `from` on, `length` seconds long, at `start` of the timeline. Its beats and parts are in the
/// file's time: they go along when it is moved or trimmed.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Song {
    pub id: SongId,
    /// its name in the timeline's folder, or `<name>/<path in there>` in a linked one (`SongFolders`)
    pub file: String,
    /// seconds from the timeline's start
    pub start: f64,
    /// where in the file it begins
    #[serde(default)]
    pub from: f64,
    pub length: f64,
    /// the outputs each of the file's channels is heard on (None: as usual, `SoundOutputs::usual`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub outputs: Option<ChannelOutputs>,
    pub grid: BeatGrid,
    /// intro, verse, drop, …, by time
    #[serde(default)]
    pub parts: Vec<SongPart>,
}

/// A part of a song, until the next one.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SongPart {
    /// seconds in the file
    pub at: f64,
    pub name: String,
    /// what is shown in it stays as it is: a controller refuses edits that would change it
    #[serde(default)]
    pub locked: bool,
}

/// The sound files a song can be, by their extension.
const SOUND_FILES: [&str; 10] = ["wav", "mp3", "flac", "m4a", "mp4", "aac", "aif", "aiff", "ogg", "oga"];

/// Whether the file `path` can be a song, by its name.
pub fn is_song(path: &Path) -> bool {
    let extension = path.extension().map(|extension| extension.to_string_lossy().to_lowercase());
    extension.is_some_and(|extension| SOUND_FILES.contains(&extension.as_str()))
}

impl Song {
    /// The moment it is over.
    pub fn end(&self) -> f64 {
        self.start + self.length
    }

    /// The seconds in the file at `time` (None: it does not play then).
    pub fn file_time(&self, time: f64) -> Option<f64> {
        (self.start <= time && time < self.end()).then(|| time - self.start + self.from)
    }

    /// Only what makes sense (None: no song at all).
    pub(super) fn cleaned(mut self) -> Option<Song> {
        if !is_moment(self.start) || !is_moment(self.from) || !is_length(self.length) || self.file.is_empty() {
            return None;
        }
        self.parts.retain(|part| part.at.is_finite());
        self.parts.sort_by(|a, b| a.at.total_cmp(&b.at));
        Some(Song { grid: self.grid.cleaned(), ..self })
    }
}
