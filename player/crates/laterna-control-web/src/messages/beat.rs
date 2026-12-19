//! `{"beat": …}`: the tempo (TAP, resync, twice or half as fast, a number, from the sound or not), the sound inputs
//! looked for again, or the sound's settings.

use laterna_core::api::command::{BeatCommand, TempoScale};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Deserialize, TS)]
#[serde(untagged)]
pub enum BeatMessage {
    Tap { tap: bool },
    Resync { resync: bool },
    Scale { scale: TempoScale },
    Bpm { bpm: f64 },
    /// the tempo from the sound, or only from taps
    Auto { auto: bool },
    /// the sound inputs looked for again
    Look { look: bool },
    Settings(SoundSettings),
}

/// Some of the sound's settings: the input by name, its channels ("1", "1,2", "3-4"; "": all), attack and release in
/// seconds.
#[derive(Serialize, Deserialize, TS)]
pub struct SoundSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub input: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub channels: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attack: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub release: Option<f64>,
}

impl From<BeatMessage> for BeatCommand {
    fn from(message: BeatMessage) -> BeatCommand {
        match message {
            BeatMessage::Tap { .. } => BeatCommand::Tap,
            BeatMessage::Resync { .. } => BeatCommand::Resync,
            BeatMessage::Scale { scale } => BeatCommand::Scale(scale),
            BeatMessage::Bpm { bpm } => BeatCommand::Bpm(bpm),
            BeatMessage::Auto { auto } => BeatCommand::Auto(auto),
            BeatMessage::Look { .. } => BeatCommand::Look,
            BeatMessage::Settings(settings) => BeatCommand::Settings(serde_json::to_value(settings).unwrap_or_default()),
        }
    }
}
