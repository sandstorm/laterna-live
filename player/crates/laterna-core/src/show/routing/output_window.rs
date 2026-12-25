//! `OutputWindow`: a window of the show, an output like a DeckLink connector or a Syphon server. Which source it shows
//! is its route's (`route::Route`).

use serde::{Deserialize, Serialize};

use crate::show::routing::display::DisplayId;
use crate::show::settings::{FullScreen, KeepAfloat};

/// A window of the show, the same as long as its output is in the routing. As JSON: its number, from 1.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct WindowId(pub u32);

impl WindowId {
    /// The first number none of `taken` has.
    pub fn free(taken: &[WindowId]) -> WindowId {
        let next = (1..).map(WindowId).find(|id| !taken.contains(id));
        next.unwrap_or(WindowId(1))
    }
}

/// A window and where it is: `{"id": 1, "display": 1, "fullScreen": true, "keepAfloat": false}`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct OutputWindow {
    pub id: WindowId,
    /// the display it is on (None: the main display)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub display: Option<DisplayId>,
    #[serde(default)]
    pub full_screen: FullScreen,
    /// (kept while it is full screen, for when it no longer is)
    #[serde(default)]
    pub keep_afloat: KeepAfloat,
}

impl OutputWindow {
    /// A plain window on the main display.
    pub fn new(id: WindowId) -> OutputWindow {
        OutputWindow { id, display: None, full_screen: FullScreen(false), keep_afloat: KeepAfloat(false) }
    }

    /// The display it fills (none chosen: the main one, the first). None: it is a window on it.
    pub fn fills(&self) -> Option<DisplayId> {
        self.full_screen.0.then(|| self.display.unwrap_or(DisplayId(0)))
    }

    /// It is above other windows now.
    pub fn afloat(&self) -> bool {
        self.keep_afloat.0 && !self.full_screen.0
    }
}
