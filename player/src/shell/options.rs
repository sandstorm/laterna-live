//! What the shell is started with: the switcher's start (`Start`) and the main thread's options (`Options`).

use std::path::PathBuf;
use std::sync::Arc;

use laterna_core::ports::{ConfigStore, OutputFactory, SourceLoader, Store};
use laterna_core::show::catalog::Catalog;
use laterna_core::show::settings::WindowMode;
use laterna_switcher::clock::FrameRate;
use laterna_switcher::switcher::{self, Wizard};
use laterna_switcher::Switcher;

use crate::wiring::controllers::Controllers;

/// What the switcher is started with, once the GL context is there.
pub struct Start {
    pub switcher: switcher::Config,
    /// the show's scenes
    pub catalog: Catalog,
    /// where its state is kept
    pub store: Arc<dyn Store>,
    /// loads its scenes
    pub sources: Arc<dyn SourceLoader>,
    /// the controllers and workers beside the switcher, started once it runs
    pub controllers: Box<dyn FnOnce(&Switcher) -> Controllers>,
}

pub struct Options {
    pub outputs: Arc<dyn OutputFactory>,
    /// where Setup saves (None with --folder: changes last until quit)
    pub config: Option<Arc<dyn ConfigStore>>,
    pub wizard: Option<Wizard>,
    /// show.json "keepDisplayMode": the display a window fills is not switched to the show's mode
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub keep_display_mode: bool,
    pub vsync: bool,
    pub screenshots: Option<PathBuf>,
    /// --seconds: quit after this long
    pub seconds: Option<f64>,
    /// --headless: outputs only, the main loop paced at `frame_rate`
    pub window_mode: WindowMode,
    pub frame_rate: FrameRate,
    /// the measuring run's table goes here too
    pub measure_out: Option<PathBuf>,
}
