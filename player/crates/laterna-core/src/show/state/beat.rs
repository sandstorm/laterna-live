//! The beat's input and its smoothing, as chosen on the page.

use serde::{Deserialize, Serialize};

/// The beat's input and its smoothing, chosen on the page.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BeatSettings {
    /// a device's name ("": none), or `BeatSettings::MUSIC_PLAYER`
    pub input: String,
    /// "1", "1,2", "3-4" ("": all)
    pub channels: String,
    /// the input's loudness is evened out before the scenes hear it: `level` is then a correction
    #[serde(rename = "autoLevel")]
    pub auto_level: bool,
    /// how loud the scenes hear the input: dB, 0 as it comes in (or as it is evened out)
    pub level: f64,
    /// seconds
    pub attack: f64,
    pub release: f64,
}

/// Some of the settings changed (None: as it is): the input by name, its channels ("1", "1,2", "3-4"; "": all),
/// its level in dB, attack and release in seconds.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub input: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub channels: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub level: Option<f64>,
    /// switched on, the level starts at 0 again
    #[serde(default, rename = "autoLevel", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub auto_level: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub release: Option<f64>,
}

impl Default for BeatSettings {
    fn default() -> BeatSettings {
        BeatSettings { input: String::new(), channels: String::new(), auto_level: false, level: 0.0, attack: 0.01, release: 0.25 }
    }
}

impl BeatSettings {
    /// The input that is no device: what the music player plays.
    pub const MUSIC_PLAYER: &str = "@music";

    pub fn hears_music_player(&self) -> bool {
        self.input == BeatSettings::MUSIC_PLAYER
    }

    /// `self` with the `changes` (channels that are not a list of numbers: all; level within -20..=40, evened out
    /// -12..=12;
    /// seconds within 0.001..=5).
    pub fn with(&self, changes: &SoundSettings) -> BeatSettings {
        let secs = |s: Option<f64>, old: f64| s.filter(|s| s.is_finite()).map_or(old, |s| s.clamp(0.001, 5.0));
        let channels = changes.channels.clone().unwrap_or_else(|| self.channels.clone());
        let channels = Some(channels).filter(|c| c.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '-')).unwrap_or_default();
        let auto_level = changes.auto_level.unwrap_or(self.auto_level);
        let level = if auto_level && !self.auto_level { 0.0 } else { self.level };
        let (lowest, highest) = if auto_level { (-12.0, 12.0) } else { (-20.0, 40.0) };
        BeatSettings {
            auto_level,
            input: changes.input.clone().unwrap_or_else(|| self.input.clone()),
            channels,
            level: changes.level.filter(|level| level.is_finite()).unwrap_or(level).clamp(lowest, highest),
            attack: secs(changes.attack, self.attack),
            release: secs(changes.release, self.release),
        }
    }

    /// Only what makes sense (as `with` takes it).
    pub fn cleaned(self) -> BeatSettings {
        let all = SoundSettings { input: Some(self.input), channels: Some(self.channels), auto_level: Some(self.auto_level), level: Some(self.level), attack: Some(self.attack), release: Some(self.release) };
        BeatSettings::default().with(&all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_cleaned() {
        let s = BeatSettings::default().with(&SoundSettings { input: Some("Mic".into()), channels: Some("1-2".into()), level: Some(50.0), attack: Some(99.0), ..Default::default() });
        assert_eq!((s.input.as_str(), s.channels.as_str(), s.level, s.attack, s.release), ("Mic", "1-2", 40.0, 5.0, 0.25));
        assert_eq!(s.with(&SoundSettings { channels: Some("x;".into()), ..Default::default() }).channels, "");
        assert_eq!(s.with(&SoundSettings::default()), s);
        let auto = s.with(&SoundSettings { auto_level: Some(true), ..Default::default() });
        assert_eq!((auto.auto_level, auto.level), (true, 0.0), "a level set by hand is no correction");
        assert_eq!(auto.with(&SoundSettings { level: Some(40.0), ..Default::default() }).cleaned().level, 12.0);
    }
}
