//! The sound files of the timelines and the music player, and the sound outputs, as control surfaces see them.

use std::sync::Arc;

use serde::Serialize;

use crate::api::command::SceneId;

/// Waveform peaks a second (`SongFacts::peaks`).
pub const PEAKS_PER_SECOND: u32 = 50;

/// Who plays a sound file: each knows its files by names of its own.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum SongOwner {
    /// the music player's playlist
    Music,
    /// the timeline that is this scene
    Timeline(SceneId),
}

/// A sound file in its owner's folder, or one of a linked folder that the owner uses.
#[derive(Clone, PartialEq, Debug)]
pub struct SongFileView {
    pub owner: SongOwner,
    /// its name as songs have it (`Song::file`)
    pub file: String,
    pub state: SongFileState,
}

#[derive(Clone, PartialEq, Debug)]
pub enum SongFileState {
    /// not read yet
    Waiting,
    /// read; its tempo may still be looked for
    Ready(SongFacts),
    Failed(String),
}

/// What is known of a sound file.
#[derive(Clone, PartialEq, Debug)]
pub struct SongFacts {
    pub seconds: f64,
    pub channels: usize,
    pub tempo: SongTempo,
    /// None: it is silent
    pub loudness: Option<SongLoudness>,
    /// how loud it is, 0..255, `PEAKS_PER_SECOND`
    pub peaks: Arc<Vec<u8>>,
}

/// How loud a song is as a whole.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SongLoudness {
    /// integrated loudness (EBU R 128), LUFS
    pub integrated: f64,
    /// its loudest sample, dB (0: as loud as a sample can be)
    pub peak: f64,
}

/// What songs are matched to, LUFS (what the streaming services play at).
pub const TARGET_LOUDNESS: f64 = -14.0;

impl SongLoudness {
    /// The dB that bring it to `TARGET_LOUDNESS`, or as near as it gets without clipping.
    pub fn match_gain(&self) -> f64 {
        let wanted = TARGET_LOUDNESS - self.integrated;
        wanted.min((-self.peak).max(0.0))
    }
}

/// The tempo as found in the file.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SongTempo {
    Looking,
    /// no clear beat
    None,
    /// `first`: seconds in the file of its first bar's first beat
    Found { bpm: f64, first: f64 },
}

/// The sound outputs as they are now.
#[derive(Clone, PartialEq, Debug, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundView {
    /// this computer's sound devices
    pub devices: Vec<SoundDevice>,
    /// the device that is open: its name, channels and rate (None: none is)
    pub open: Option<String>,
    /// what is not heard, and why
    pub warnings: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundDevice {
    pub name: String,
    pub channels: u16,
}
