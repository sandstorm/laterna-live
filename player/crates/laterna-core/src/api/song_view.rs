//! The sound files beside a timeline and the sound outputs, as control surfaces see them.

use std::sync::Arc;

use serde::Serialize;

use crate::api::command::SceneId;

/// Waveform peaks a second (`SongFacts::peaks`).
pub const PEAKS_PER_SECOND: u32 = 50;

/// A sound file in a timeline's folder, or one of a linked folder that the timeline uses.
#[derive(Clone, PartialEq, Debug)]
pub struct SongFileView {
    /// the timeline
    pub scene: SceneId,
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
    /// how loud it is, 0..255, `PEAKS_PER_SECOND`
    pub peaks: Arc<Vec<u8>>,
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
