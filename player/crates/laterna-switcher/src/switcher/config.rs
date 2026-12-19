//! What the switcher is started with (`Config`, `Ports`) and what it tells the window side (`MeInfo`, `Ending`).

use std::sync::Arc;

use laterna_base_gl::ShareGroup;
use laterna_core::ports::{ConfigStore, OutputFactory, Windows};
use laterna_core::show::config::MeSpec;

use crate::clock::FrameRate;
use crate::me::Frames;
use super::measure;
use super::setup::Wizard;

/// How the show runs.
pub struct Config {
    pub mes: Vec<MeSpec>,
    /// what drives the show clock: "internal", an ME's name, or None (the ME with a DeckLink output, else the
    /// internal clock; with one ME that ME)
    pub clock: Option<String>,
    /// the show's frame rate (the internal clock, the MEs without one of their own)
    pub frame_rate: FrameRate,
    /// swaps of the output windows wait for the display
    pub vsync: bool,
    /// AUTO / FTB duration in seconds
    pub rate: f64,
    /// every ME starts with automix on
    pub automix: bool,
    /// program, preview and SEL as they were when the show last ran (else: black, the first scene on preview)
    pub restore: bool,
    /// a scene saved in the editor reloads on air too (else only on preview)
    pub reload_on_air: bool,
    /// the multiview window floats above other windows
    pub on_top: bool,
    /// there are windows (the multiview, output windows)
    pub multiview: bool,
    /// every scene on air in turn, measured (`measure`); the operator's ME commands are ignored while it runs
    pub measure: Option<measure::Settings>,
}

/// What the switcher works with besides the show.
pub struct Ports {
    pub outputs: Arc<dyn OutputFactory>,
    /// where the routing, the frame rate and the MEs are saved (None: changes last until the end)
    pub config: Option<Arc<dyn ConfigStore>>,
    pub windows: Arc<dyn Windows>,
    /// the DeckLink setup (None: there is none)
    pub wizard: Option<Wizard>,
    /// the log's newest lines, for the snapshot
    pub log: fn(usize) -> Vec<String>,
    /// the MEs share their frames' textures with this group (the multiview's context)
    pub gl: ShareGroup,
}

/// An ME as the window side needs it.
#[derive(Clone)]
pub struct MeInfo {
    pub name: String,
    pub frames: Arc<Frames>,
    /// its output window as configured: (display, fullscreen)
    pub window: Option<(Option<usize>, bool)>,
    /// its output window opens at the start
    pub window_open: bool,
    /// its frame rate at the start
    pub frame_rate: FrameRate,
}

/// Why the switcher wants to end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ending {
    /// the measuring run is done
    Measured,
    /// another number of MEs: start again with them
    Restart,
}
