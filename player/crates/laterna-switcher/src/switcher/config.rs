//! What the switcher is started with (`Config`, `Ports`) and what it tells the window side (`MeInfo`, `Ending`).

use std::sync::Arc;

use laterna_base_gl::ShareGroup;
use laterna_core::ports::{ConfigStore, OutputFactory, TimelineStore, Windows};
use laterna_core::show::automix::Automix;
use laterna_core::show::config::{MeName, MeSpec, MultiviewWindow, OutputWindow, Reference};
use laterna_core::show::settings::{AlwaysOnTop, EditorReload, Startup, TransitionRate, WindowMode};

use crate::clock::FrameRate;
use crate::me::Frames;
use super::measure;
use super::setup::Wizard;

/// How the show runs.
pub struct Config {
    pub mes: Vec<MeSpec>,
    /// what drives the show clock (None: the ME with a DeckLink output, else the internal clock; with one ME that ME)
    pub reference: Option<Reference>,
    /// the show's frame rate (the internal clock, the MEs without one of their own)
    pub frame_rate: FrameRate,
    /// swaps of the output windows wait for the display
    pub vsync: bool,
    /// how long an AUTO, an FTB or a DSK's fade takes at the start
    pub transition_rate: TransitionRate,
    /// every ME starts running itself (None: automix off)
    pub automix: Option<Automix>,
    /// program, preview and SEL as they were when the show last ran, or black, the first scene on preview
    pub startup: Startup,
    /// a scene saved in the editor reloads on preview only, or on program too
    pub editor_reload: EditorReload,
    /// the multiview's window (None: the show has none)
    pub multiview: Option<MultiviewWindow>,
    /// the multiview window stays above other windows while it floats
    pub always_on_top: AlwaysOnTop,
    /// with windows (the multiview, output windows), or without
    pub window_mode: WindowMode,
    /// every scene on air in turn, measured (`measure`); the operator's ME commands are ignored while it runs
    pub measure: Option<measure::Settings>,
}

/// What the switcher works with besides the show.
pub struct Ports {
    pub outputs: Arc<dyn OutputFactory>,
    /// where the routing, the frame rate and the MEs are saved (None: changes last until the end)
    pub config: Option<Arc<dyn ConfigStore>>,
    /// where the show's timelines are kept
    pub timelines: Arc<dyn TimelineStore>,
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
    pub name: MeName,
    pub frames: Arc<Frames>,
    /// its output window as configured
    pub window: Option<OutputWindow>,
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
