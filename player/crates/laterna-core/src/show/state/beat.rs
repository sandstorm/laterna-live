//! The beat's input and its smoothing, as chosen on the page.

use serde::{Deserialize, Serialize};

/// The beat's input and its smoothing, chosen on the page.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BeatSettings {
    /// a device's name ("": none)
    pub input: String,
    /// "1", "1,2", "3-4" ("": all)
    pub channels: String,
    /// seconds
    pub attack: f64,
    pub release: f64,
}

/// Some of the settings changed (None: as it is): the input by name, its channels ("1", "1,2", "3-4"; "": all),
/// attack and release in seconds.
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
    pub attack: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub release: Option<f64>,
}

impl Default for BeatSettings {
    fn default() -> BeatSettings {
        BeatSettings { input: String::new(), channels: String::new(), attack: 0.01, release: 0.25 }
    }
}

impl BeatSettings {
    /// `self` with the `changes` (channels that are not a list of numbers: all; seconds within 0.001..=5).
    pub fn with(&self, changes: &SoundSettings) -> BeatSettings {
        let secs = |s: Option<f64>, old: f64| s.filter(|s| s.is_finite()).map_or(old, |s| s.clamp(0.001, 5.0));
        let channels = changes.channels.clone().unwrap_or_else(|| self.channels.clone());
        let channels = Some(channels).filter(|c| c.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '-')).unwrap_or_default();
        BeatSettings {
            input: changes.input.clone().unwrap_or_else(|| self.input.clone()),
            channels,
            attack: secs(changes.attack, self.attack),
            release: secs(changes.release, self.release),
        }
    }

    /// Only what makes sense (as `with` takes it).
    pub fn cleaned(self) -> BeatSettings {
        let all = SoundSettings { input: Some(self.input), channels: Some(self.channels), attack: Some(self.attack), release: Some(self.release) };
        BeatSettings::default().with(&all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_cleaned() {
        let s = BeatSettings::default().with(&SoundSettings { input: Some("Mic".into()), channels: Some("1-2".into()), attack: Some(99.0), release: None });
        assert_eq!((s.input.as_str(), s.channels.as_str(), s.attack, s.release), ("Mic", "1-2", 5.0, 0.25));
        assert_eq!(s.with(&SoundSettings { channels: Some("x;".into()), ..Default::default() }).channels, "");
        assert_eq!(s.with(&SoundSettings::default()), s);
    }
}
