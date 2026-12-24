//! The tempo and the sound.

use serde::{Deserialize, Serialize};

use crate::show::state::SoundSettings;

/// The tempo and the sound.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum BeatCommand {
    Tap,
    /// the beat starts now
    Resync,
    Scale { scale: TempoScale },
    Bpm { bpm: f64 },
    /// the tempo from the sound (true), or only from taps
    AutoTempo { on: bool },
    /// the sound inputs looked for again
    FindInputs,
    /// some of the sound's settings, kept in the show's state
    Sound(SoundSettings),
}

/// The tempo halved or doubled (the beat keeps its place in the bar).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum TempoScale {
    Half,
    Double,
}

impl TempoScale {
    pub fn factor(self) -> f64 {
        match self {
            TempoScale::Half => 0.5,
            TempoScale::Double => 2.0,
        }
    }
}
