//! How a show runs, one value type each (the same name on the command line, in show.json and the Web UI):
//! `WindowMode`, `Startup`, `ShowMode`, `EditorReload`, `FullScreen`, `FadesWithFtb`, `Open`, `KeepAfloat`, `AutoRestart`, `AutomixPicks`.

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

/// An output goes black with its ME's FTB (true), or stays as it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FadesWithFtb(pub bool);

/// An output is on (true), or switched off with its settings kept: nothing is opened for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Open(pub bool);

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_json() {
        assert_eq!(serde_json::to_value(EditorReload::PreviewOnly).unwrap(), json!("preview"));
        assert_eq!(serde_json::to_value(Startup::LastOnAir).unwrap(), json!("lastOnAir"));
        assert_eq!(serde_json::to_value(KeepAfloat(false)).unwrap(), json!(false));
    }
}
