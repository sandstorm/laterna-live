//! The songs of the timelines and where they are heard: the sound files beside each timeline (their waveforms only when
//! asked for: GET /api/song/peaks), the show's sound outputs, this computer's devices.

use std::collections::BTreeMap;

use laterna_core::api::command::SceneId;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::api::song_view::{SongFacts, SongFileState, SongFileView, SongOwner, SongTempo, SoundView};
use laterna_core::show::state::SoundOutputs;
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SoundPart {
    /// where songs are heard, as set
    pub settings: SoundOutputs,
    /// the devices there are, the one that is open, what is not heard and why
    pub now: SoundView,
    /// the names of the linked folders with sound files (what is in them: GET /api/song-folders)
    pub folders: Vec<String>,
    /// per timeline the sound files it can use
    pub songs: BTreeMap<SceneId, Vec<SongFile>>,
}

/// A sound file in a timeline's folder, or one of a linked folder that it uses.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SongFile {
    /// its name in the timeline's folder; `<folder>/<path in there>`: in a linked one
    pub file: String,
    /// why it cannot be played
    pub error: Option<String>,
    /// seconds (null: it is not read yet)
    pub seconds: Option<f64>,
    pub channels: usize,
    /// its tempo is still looked for
    pub looking: bool,
    /// null: no clear beat, or none found yet
    pub beat: Option<FoundBeat>,
}

/// A song's beat as found in its sound.
#[derive(Serialize, TS)]
pub struct FoundBeat {
    pub bpm: f64,
    /// seconds in the file of its first bar's first beat
    pub first: f64,
}

pub(super) fn sound(snapshot: &Snapshot) -> SoundPart {
    let mut songs: BTreeMap<SceneId, Vec<SongFile>> = BTreeMap::new();
    for view in snapshot.songs.iter() {
        if let SongOwner::Timeline(scene) = &view.owner {
            songs.entry(scene.clone()).or_default().push(song_file(view));
        }
    }
    SoundPart { settings: snapshot.state.sound(), now: snapshot.sound.clone(), folders: snapshot.state.song_folders().iter().map(|(name, _)| name.to_string()).collect(), songs }
}

fn song_file(view: &SongFileView) -> SongFile {
    let unread = SongFile { file: view.file.clone(), error: None, seconds: None, channels: 0, looking: true, beat: None };
    match &view.state {
        SongFileState::Waiting => unread,
        SongFileState::Failed(error) => SongFile { error: Some(error.clone()), looking: false, ..unread },
        SongFileState::Ready(facts) => {
            let beat = if let SongTempo::Found { bpm, first } = facts.tempo { Some(FoundBeat { bpm, first }) } else { None };
            SongFile { seconds: Some(facts.seconds), channels: facts.channels, looking: facts.tempo == SongTempo::Looking, beat, ..unread }
        }
    }
}

/// Whose sound files an address names: the timeline's `scene`, or (None) the music player's.
pub fn song_owner(scene: Option<String>) -> SongOwner {
    scene.map_or(SongOwner::Music, |scene| SongOwner::Timeline(SceneId(scene)))
}

/// What is known of the sound file `file` of `owner` (None: there is none, or it is not read yet).
pub fn song_facts<'a>(snapshot: &'a Snapshot, owner: &SongOwner, file: &str) -> Option<&'a SongFacts> {
    let view = snapshot.songs.iter().find(|view| view.owner == *owner && view.file == file)?;
    if let SongFileState::Ready(facts) = &view.state { Some(facts) } else { None }
}
