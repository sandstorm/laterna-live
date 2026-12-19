//! What the shell is started with: the switcher's start (`Start`) and the main thread's options (`Options`).

use std::path::PathBuf;
use std::sync::Arc;

use laterna_core::ports::{ConfigStore, OutputFactory};
use laterna_switcher::clock::Rate;
use laterna_switcher::show::Show;
use laterna_switcher::switcher::{self, Switcher, Wizard};

use crate::surfaces::Surfaces;

/// What the switcher is started with, once the multiview's GL context is there.
pub struct Start {
    pub switcher: switcher::Config,
    pub show: Show,
    /// the control surfaces and workers beside the switcher, started once it runs
    pub surfaces: Box<dyn FnOnce(&Switcher) -> Surfaces>,
}

pub struct Options {
    pub outputs: Arc<dyn OutputFactory>,
    /// where Setup saves (None with --folder: changes last until quit)
    pub config: Option<Arc<dyn ConfigStore>>,
    pub wizard: Option<Wizard>,
    /// show.json "keepDisplayMode": an output's display is not switched to the show's mode
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub keep_display_mode: bool,
    pub vsync: bool,
    /// --demo "<script>": (seconds, key) pressed at that time, once
    pub script: Vec<(f64, String)>,
    pub snap_dir: Option<PathBuf>,
    /// --seconds: quit after this long
    pub seconds: Option<f64>,
    /// --no-window: outputs only, the main loop paced at this rate
    pub no_window: bool,
    pub fps: Rate,
    /// the measuring run's table goes here too
    pub measure_out: Option<PathBuf>,
}
