//! The beat's input and its smoothing, as chosen on the page.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The beat's input and its smoothing, chosen on the page.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BeatSettings {
    /// a device's name ("": none)
    pub input: String,
    /// "1", "1,2", "3-4" ("": all)
    pub channels: String,
    /// seconds
    pub attack: f64,
    pub release: f64,
}

impl Default for BeatSettings {
    fn default() -> BeatSettings {
        BeatSettings { input: String::new(), channels: String::new(), attack: 0.01, release: 0.25 }
    }
}

impl BeatSettings {
    /// `self` with what `v` says (a message from the page; what does not fit is left as it is).
    pub fn with(&self, v: &Value) -> BeatSettings {
        let text = |k: &str, old: &str| v[k].as_str().unwrap_or(old).to_string();
        let secs = |k: &str, old: f64| v[k].as_f64().filter(|s| s.is_finite()).map_or(old, |s| s.clamp(0.001, 5.0));
        let channels = Some(text("channels", &self.channels)).filter(|c| c.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '-')).unwrap_or_default();
        BeatSettings { input: text("input", &self.input), channels, attack: secs("attack", self.attack), release: secs("release", self.release) }
    }
}
