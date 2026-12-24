//! A show's configuration as it was checked at start (`show.json`): its MEs, the
//! groups of scenes, the frame rate and the reference (what drives the show clock). It does not change while the show runs; what changes the MEs
//! starts the show again.

use std::collections::HashMap;
use std::path::PathBuf;

use laterna_algo_frametime::FrameRate;

use crate::show::route::{Route, Shown};
use crate::show::settings::AutoRestart;
use crate::show::surface::Surface;

/// DSKs an ME can have.
pub const MAX_DSKS: usize = 8;

/// A display, as the window system counts them (0: the first).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DisplayId(pub usize);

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
    /// the outputs that show the multiview
    pub multiview: Vec<Route>,
    /// the surfaces the outputs may be on (`surface`)
    pub surfaces: Vec<Surface>,
    /// true leaves the display of a full screen window as it is set (default, macOS: full HD at the show's frame
    /// rate while the window is open)
    pub keep_display_mode: bool,
}

impl ShowConfig {
    /// All outputs: the MEs', then the multiview's.
    pub fn routes(&self) -> Vec<Route> {
        self.mes.iter().flat_map(|me| &me.routes).chain(&self.multiview).cloned().collect()
    }

    /// Each output of `routes` to the ME it shows, or to the multiview.
    pub fn route(&mut self, routes: &[Route]) {
        for me in &mut self.mes {
            me.routes = routes.iter().filter(|route| route.shows_me(&me.name)).cloned().collect();
        }
        self.multiview = routes.iter().filter(|route| route.shows == Shown::Multiview).cloned().collect();
    }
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

/// A folder of scenes for the show, as JSON `{"name": "Backgrounds", "folder": "led"}`; `folder`: relative to the show's, as
/// show.json has it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewGroup {
    pub name: String,
    pub folder: String,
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
}

/// An ME as it is to be saved: its name before (None: a new ME), its name, size, DSKs and frame rate (None: not
/// set, the show's). Its JSON is that of show.json's "mes", with "was".
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeEdit {
    pub was: Option<MeName>,
    pub name: MeName,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub dsks: Option<u32>,
    #[cfg_attr(feature = "ts", ts(as = "Option<f64>"))]
    pub frame_rate: Option<FrameRate>,
}
