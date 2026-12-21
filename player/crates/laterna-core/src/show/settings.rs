//! How a show runs, one value type each (the same name on the command line, in show.json and the Web UI):
//! `WindowMode`, `Startup`, `ShowMode`, `EditorReload`, `FullScreen`, `KeepAfloat`, `AutoRestart`, `AutomixPicks`,
//! `TransitionRate`.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// With windows (the multiview, output windows) or without (`--headless`: outputs only).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum WindowMode {
    #[default]
    Windows,
    Headless,
}

/// What the show starts with: what was on air when it last ran (as an ATEM's startup state), or black and nothing
/// selected (`--fresh`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum Startup {
    #[default]
    LastOnAir,
    Fresh,
}

/// Why a change of the installation is refused in `ShowMode::Show`.
pub const NOT_IN_SETUP_MODE: &str = "not in setup mode: switch it on in Setup";

/// Whether the installation may be changed: the routing, the surfaces, the show's settings, and test images on the
/// outputs (`Command::needs_setup`). A show starts as a `Show`: a slip of the hand on any tablet changes none of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub enum ShowMode {
    #[default]
    Show,
    Setup,
}

/// A scene saved in the cables editor reloads on preview only, or on program too (`--editor-reload preview|program`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum EditorReload {
    #[serde(rename = "preview")]
    #[cfg_attr(feature = "ts", ts(rename = "preview"))]
    PreviewOnly,
    #[default]
    #[serde(rename = "program")]
    #[cfg_attr(feature = "ts", ts(rename = "program"))]
    AlsoProgram,
}

/// An output window fills its display (true), or is a window on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FullScreen(pub bool);

/// An output window stays above the other windows of the computer while it is not full screen (true).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct KeepAfloat(pub bool);

/// A scene starts from its first frame when it is taken (it waits there while on preview: `held`), or runs on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AutoRestart(pub bool);

/// Automix may pick a scene (it does unless its settings say not to: a plain colour is no show).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AutomixPicks(pub bool);

impl Default for AutomixPicks {
    fn default() -> AutomixPicks {
        AutomixPicks(true)
    }
}

/// How long an AUTO, an FTB or a DSK's fade takes (an ATEM's "rate"). As JSON: seconds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug, Serialize, Deserialize)]
#[serde(into = "f64", from = "f64")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "f64"))]
pub struct TransitionRate(pub Duration);

impl TransitionRate {
    pub const STEP: Duration = Duration::from_millis(250);
    const MAX: Duration = Duration::from_secs(10);

    /// `seconds` (not finite or below 0: none).
    pub fn from_secs(seconds: f64) -> TransitionRate {
        TransitionRate(Duration::try_from_secs_f64(seconds).unwrap_or_default().min(TransitionRate::MAX))
    }

    pub fn secs(self) -> f64 {
        self.0.as_secs_f64()
    }

    /// A step longer (at most 10 s).
    pub fn longer(self) -> TransitionRate {
        TransitionRate((self.0 + TransitionRate::STEP).min(TransitionRate::MAX))
    }

    /// A step shorter (at least none: a cut).
    pub fn shorter(self) -> TransitionRate {
        TransitionRate(self.0.saturating_sub(TransitionRate::STEP))
    }
}

impl Default for TransitionRate {
    fn default() -> TransitionRate {
        TransitionRate(Duration::from_secs(1))
    }
}

impl From<f64> for TransitionRate {
    fn from(seconds: f64) -> TransitionRate {
        TransitionRate::from_secs(seconds)
    }
}

impl From<TransitionRate> for f64 {
    fn from(rate: TransitionRate) -> f64 {
        rate.secs()
    }
}

impl std::str::FromStr for TransitionRate {
    type Err = String;
    fn from_str(s: &str) -> Result<TransitionRate, String> {
        let seconds: f64 = s.trim().parse().map_err(|_| format!("not a number of seconds: {}", s))?;
        (seconds.is_finite() && seconds >= 0.0).then(|| TransitionRate::from_secs(seconds)).ok_or_else(|| format!("seconds, 0 or more: {}", s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_json() {
        assert_eq!(serde_json::to_value(TransitionRate::from_secs(1.5)).unwrap(), json!(1.5));
        assert_eq!(serde_json::to_value(EditorReload::PreviewOnly).unwrap(), json!("preview"));
        assert_eq!(serde_json::to_value(Startup::LastOnAir).unwrap(), json!("lastOnAir"));
        assert_eq!(serde_json::to_value(KeepAfloat(false)).unwrap(), json!(false));
        assert_eq!("0.5".parse::<TransitionRate>(), Ok(TransitionRate(Duration::from_millis(500))));
        assert!("-1".parse::<TransitionRate>().is_err());
    }

    #[test]
    fn rate_steps() {
        let rate = TransitionRate::from_secs(0.1);
        assert_eq!(rate.shorter(), TransitionRate(Duration::ZERO));
        assert_eq!(rate.longer().secs(), 0.35);
        assert_eq!(TransitionRate::from_secs(99.0).longer().secs(), 10.0);
    }
}
