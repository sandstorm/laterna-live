//! `<show>/show.json` as laterna-core's `ConfigStore`: read and checked into a `ShowConfig` (`parse`), and the few
//! parts written back (`write`: the MEs as `edit_mes` changes them, the groups as `edit_groups` does, the routing, the
//! frame rate). Everything else in the file stays as it is. A file from before windows were outputs is read as well
//! (`older`) and written in today's shape.

mod edit_groups;
mod edit_mes;
mod older;
mod parse;
mod write;

use std::path::{Path, PathBuf};

use laterna_core::ports::ConfigStore;
use laterna_core::show::config::{GroupEdit, MeName, ShowConfig, ShowMes};
use laterna_core::show::route::Route;
use laterna_core::FrameRate;
use serde_json::Value;

/// `<dir>/show.json`.
pub struct ShowJson {
    dir: PathBuf,
}

impl ShowJson {
    pub fn new(dir: &Path) -> ShowJson {
        ShowJson { dir: dir.to_path_buf() }
    }

    /// The configuration, if a show can start with it.
    pub fn startable(&self) -> Result<ShowConfig, String> {
        self.read()
    }

    fn file(&self) -> PathBuf {
        self.dir.join("show.json")
    }
}

impl ConfigStore for ShowJson {
    fn read(&self) -> Result<ShowConfig, String> {
        parse::read(&self.dir)
    }
    fn mes(&self) -> Option<ShowMes> {
        write::mes_summary(&self.file())
    }
    fn save_routes(&self, routes: &[Route]) -> Result<(), String> {
        write::save_routes(&self.file(), routes)
    }
    fn save_for_restart(&self, routes: &[Route], frame_rate: Option<FrameRate>) -> Result<(), String> {
        write::save_for_restart(&self.file(), routes, frame_rate)
    }
    fn save_mes(&self, mes: &Value) -> Result<Vec<(MeName, MeName)>, String> {
        write::save_mes(&self.file(), mes)
    }
    fn save_groups(&self, edit: &GroupEdit) -> Result<(), String> {
        write::save_groups(&self.file(), edit)
    }
    fn take_back(&self) -> Result<bool, String> {
        write::take_back(&self.file())
    }
}
