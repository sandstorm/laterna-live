//! A show's configuration as it was checked at start (`show.json`): its MEs, the
//! groups of scenes, the frame rate and the clock. It does not change while the show runs; what changes the MEs
//! starts the show again.

use std::collections::HashMap;
use std::path::PathBuf;

use laterna_algo_frametime::FrameRate;

use crate::show::route::Route;
use crate::show::settings::{AlwaysOnTop, AutoRestart};

/// Key layers an ME can have.
pub const MAX_KEYS: usize = 8;

/// A show: its MEs, the groups of scenes, the frame rate and what drives the show clock.
#[derive(Clone, Debug)]
pub struct ShowConfig {
    pub mes: Vec<MeSpec>,
    pub groups: Vec<Group>,
    pub frame_rate: Option<FrameRate>,
    /// "internal" or an ME's name
    pub clock: Option<String>,
    /// the multiview window above other windows, or not (None: above)
    pub always_on_top: Option<AlwaysOnTop>,
    /// true leaves the display of a fullscreen output as it is set (default, macOS: full HD at the show's frame
    /// rate while the output is open)
    pub keep_display_mode: bool,
}

/// A group of scenes: a folder of the show, each subfolder one scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub folder: PathBuf,
    /// its scenes restart on take, or not (None: by role)
    pub auto_restart: Option<AutoRestart>,
}

/// An ME's settings; unset: from the outputs / the show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeConfig {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub frame_rate: Option<FrameRate>,
    /// its key layers (default 2, at most MAX_KEYS)
    pub keys: Option<usize>,
}

impl MeConfig {
    /// From flags / show.json fields (as strings); a bad number is an error.
    pub fn from_flags(f: &HashMap<String, String>) -> Result<MeConfig, String> {
        fn num<T: std::str::FromStr>(f: &HashMap<String, String>, k: &str) -> Result<Option<T>, String> {
            f.get(k).map(|v| v.parse().map_err(|_| format!("bad {}: {}", k, v))).transpose()
        }
        let c = MeConfig { width: num(f, "width")?, height: num(f, "height")?, frame_rate: num(f, "frameRate")?, keys: num(f, "keys")? };
        if c.keys.is_some_and(|k| k > MAX_KEYS) {
            return Err(format!("keys: at most {}", MAX_KEYS));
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
    pub name: String,
    pub config: MeConfig,
    pub routes: Vec<Route>,
    /// an output window (HDMI) for this ME at start: (display, fullscreen)
    pub window: Option<(Option<usize>, bool)>,
}
