//! What the switcher is started with (`Config`, `Ports`) and what it tells the window side (`MeInfo`, `Ending`).

use std::sync::Arc;

use laterna_base_gl::ShareGroup;
use laterna_show_timeline::TimelineStore;
use laterna_core::ports::{ConfigStore, OutputFactory, SourceLoader, Store, Windows};
use laterna_show_mixing::{Automix, TransitionRate};
use laterna_show_types::ids::MeName;
use laterna_core::show::config::{MeSpec, Reference};
use laterna_core::show::routing::route::Route;
use laterna_core::show::routing::surface::Surface;
use laterna_core::show::settings::{AutoRestart, EditorReload, Startup, WindowMode};

use crate::clock::FrameRate;
use crate::frames::Frames;
use super::measure;
use super::setup::Wizard;

/// How the show runs.
pub struct Config {
    pub mes: Vec<MeSpec>,
    /// what drives the show clock (None: the ME with a DeckLink output, else the internal clock; with one ME that ME)
    pub reference: Option<Reference>,
    /// the show's frame rate (the internal clock, the MEs without one of their own)
    pub frame_rate: FrameRate,
    /// swaps of an ME's pacing window wait for the display
    pub vsync: bool,
    /// how long an AUTO, an FTB or a DSK's fade takes at the start
    pub transition_rate: TransitionRate,
    /// every ME starts running itself (None: automix off)
    pub automix: Option<Automix>,
    /// program, preview and SEL as they were when the show last ran, or black, the first scene on preview
    pub startup: Startup,
    /// a scene saved in the editor reloads on preview only, or on program too
    pub editor_reload: EditorReload,
    /// the multiview's outputs
    pub multiview: Vec<Route>,
    /// the surfaces the outputs are on
    pub surfaces: Vec<Surface>,
    /// every scene restarts on take (--auto-restart), not only keys
    pub auto_restart_all: AutoRestart,
    /// with windows, or without
    pub window_mode: WindowMode,
    /// every scene on air in turn, measured (`measure`); the operator's ME commands are ignored while it runs
    pub measure: Option<measure::Settings>,
}

/// What the switcher reaches the outside world through.
pub struct Ports {
    /// where the show's state is kept
    pub store: Arc<dyn Store>,
    /// loads the scenes
    pub sources: Arc<dyn SourceLoader>,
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
    /// every context of the show is made in this group; the windows' surfaces belong to it
    pub gl: ShareGroup,
}

/// An ME as the window side needs it.
#[derive(Clone)]
pub struct MeInfo {
    pub name: MeName,
    pub frames: Arc<Frames>,
}

/// Why the switcher wants to end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ending {
    /// the measuring run is done
    Measured,
    /// the show's setup changed in a way that needs a new start (`Drastic`): it is saved
    Restart,
}
