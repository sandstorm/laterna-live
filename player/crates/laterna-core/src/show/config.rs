//! A show's configuration as it was checked at start (`show.json`): its MEs, the
//! groups of scenes, the frame rate and the reference (what drives the show clock). It does not change while the show runs; what changes the MEs
//! starts the show again.

use std::collections::HashMap;
use std::path::PathBuf;

use laterna_algo_frametime::FrameRate;

use crate::show::route::{OutputName, Route, Sink};
use crate::show::settings::{AlwaysOnTop, AutoRestart};

/// DSKs an ME can have.
pub const MAX_DSKS: usize = 8;

/// A display, as the window system counts them (0: the first).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DisplayId(pub usize);

/// An ME's output window (HDMI) as show.json has it ("window" of an ME): fullscreen on a display, or a plain window
/// (`{"display": 1, "fullscreen": true}`, `{"fullscreen": false}`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OutputWindow {
    /// None: the main display
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<DisplayId>,
    #[serde(default)]
    pub fullscreen: bool,
}

/// The multiview's window as show.json has it ("multiview" of the show): `{"display": 1, "name": "Desk"}`. Without a
/// display it floats; by default it is there, floating.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(from = "MultiviewJson", into = "MultiviewJson")]
pub struct MultiviewWindow {
    /// fullscreen on this display (None: a floating window)
    pub display: Option<DisplayId>,
    pub name: Option<OutputName>,
    /// false: switched off, its settings kept
    pub open: bool,
}

impl Default for MultiviewWindow {
    fn default() -> MultiviewWindow {
        MultiviewWindow { display: None, name: None, open: true }
    }
}

impl MultiviewWindow {
    /// The multiview's window in `routes` (None: there is none), on `display`.
    pub fn of(routes: &[Route], display: Option<DisplayId>) -> Option<MultiviewWindow> {
        let route = routes.iter().find(|route| route.sink == Sink::MultiviewWindow)?;
        Some(MultiviewWindow { display, name: route.name.clone(), open: route.open })
    }

    /// The output it is in the routing.
    pub fn route(&self) -> Route {
        Route::multiview().with_name(self.name.clone()).with_open(self.open)
    }
}

/// `MultiviewWindow` as JSON: what is as by default is left out.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MultiviewJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    display: Option<DisplayId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    open: Option<bool>,
}

impl From<MultiviewJson> for MultiviewWindow {
    fn from(json: MultiviewJson) -> MultiviewWindow {
        MultiviewWindow { display: json.display, name: json.name.as_deref().and_then(OutputName::new), open: json.open.unwrap_or(true) }
    }
}

impl From<MultiviewWindow> for MultiviewJson {
    fn from(window: MultiviewWindow) -> MultiviewJson {
        MultiviewJson { display: window.display, name: window.name.map(|name| name.as_str().to_string()), open: (!window.open).then_some(false) }
    }
}

/// The MEs as show.json has them (its "frameRate", and per ME "name", "dsks", "frameRate"), for a page that edits
/// them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShowMes {
    #[cfg_attr(feature = "ts", ts(as = "Option<f64>"))]
    pub frame_rate: Option<FrameRate>,
    pub mes: Vec<ShowMe>,
}

/// An ME as show.json has it, in `ShowMes`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShowMe {
    pub name: String,
    pub dsks: Option<usize>,
    #[cfg_attr(feature = "ts", ts(as = "Option<f64>"))]
    pub frame_rate: Option<FrameRate>,
}

/// A show: its MEs, the groups of scenes, the frame rate and what drives the show clock (`Reference`).
#[derive(Clone, Debug)]
pub struct ShowConfig {
    pub mes: Vec<MeSpec>,
    pub groups: Vec<Group>,
    pub frame_rate: Option<FrameRate>,
    /// what drives the show clock (None: the ME with a DeckLink output, else the internal clock; with one ME that ME)
    pub reference: Option<Reference>,
    /// the multiview's window (None: the show has none)
    pub multiview: Option<MultiviewWindow>,
    /// the multiview window above other windows while it floats, or not (None: above)
    pub always_on_top: Option<AlwaysOnTop>,
    /// true leaves the display of a fullscreen output as it is set (default, macOS: full HD at the show's frame
    /// rate while the output is open)
    pub keep_display_mode: bool,
}

/// An ME by its name, as files and the command line name it.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeName(pub String);

impl MeName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Maps keyed by `MeName` are looked up by `&str`.
impl std::borrow::Borrow<str> for MeName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for MeName {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Reads as the name (the show's state keys its MEs by name).
impl std::ops::Deref for MeName {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl From<&str> for MeName {
    fn from(name: &str) -> MeName {
        MeName(name.to_string())
    }
}

impl PartialEq<str> for MeName {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for MeName {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

/// What drives the show clock, as an ATEM's or a DeckLink card's reference: the internal clock, or an ME (whose
/// outputs set the pace). As text: "internal" or the ME's name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Reference {
    Internal,
    Me(MeName),
}

impl Reference {
    pub fn parse(text: &str) -> Reference {
        match text {
            "internal" => Reference::Internal,
            name => Reference::Me(MeName(name.to_string())),
        }
    }
}

impl std::fmt::Display for Reference {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Reference::Internal => f.write_str("internal"),
            Reference::Me(name) => name.fmt(f),
        }
    }
}

/// A group of scenes: a folder of the show, each subfolder one scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub folder: PathBuf,
    /// its scenes restart on take, or not (None: by role)
    pub auto_restart: Option<AutoRestart>,
}

/// A change of the show's groups. As JSON: `{"do": "add", "name": "Backgrounds", "folder": "led"}`, `{"do": "remove",
/// "folder": "led"}`; `folder`: relative to the show's, as show.json has it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum GroupEdit {
    Add { name: String, folder: String },
    /// the folder and what is in it stay on the disk
    Remove { folder: String },
}

/// An ME's settings; unset: from the outputs / the show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeConfig {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub frame_rate: Option<FrameRate>,
    /// its DSKs (default 2, at most MAX_DSKS)
    pub dsks: Option<usize>,
}

impl MeConfig {
    /// From flags / show.json fields (as strings); a bad number is an error.
    pub fn from_flags(f: &HashMap<String, String>) -> Result<MeConfig, String> {
        fn num<T: std::str::FromStr>(f: &HashMap<String, String>, k: &str) -> Result<Option<T>, String> {
            f.get(k).map(|v| v.parse().map_err(|_| format!("bad {}: {}", k, v))).transpose()
        }
        let c = MeConfig { width: num(f, "width")?, height: num(f, "height")?, frame_rate: num(f, "frameRate")?, dsks: num(f, "dsks")? };
        if c.dsks.is_some_and(|k| k > MAX_DSKS) {
            return Err(format!("dsks: at most {}", MAX_DSKS));
        }
        if c.width.is_some_and(|w| w <= 0) || c.height.is_some_and(|h| h <= 0) {
            return Err("width and height are positive".into());
        }
        Ok(c)
    }
}

/// What an ME is: a name, its settings and the outputs routed to it (`route`).
#[derive(Clone, Debug, PartialEq)]
pub struct MeSpec {
    pub name: MeName,
    pub config: MeConfig,
    pub routes: Vec<Route>,
    /// an output window (HDMI) for this ME at start
    pub window: Option<OutputWindow>,
}
