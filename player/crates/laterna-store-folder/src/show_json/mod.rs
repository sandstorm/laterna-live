//! `<show>/show.json` as laterna-core's `ConfigStore`: read and checked into a `ShowConfig` (`parse`), and the few
//! parts written back (`write`: the MEs as `edit_mes` changes them, a group as `add_group` adds it, the routing, the
//! frame rate). Everything else in the file stays as it is. A file from before windows were outputs is read as well
//! (`older`) and written in today's shape.

mod add_group;
mod edit_mes;
mod older;
mod parse;
mod write;

use std::path::{Path, PathBuf};

use laterna_core::show::routing::me_edit::MeEdit;
use laterna_core::ports::ConfigStore;
use laterna_show_types::ids::MeName;
use laterna_core::show::config::{NewGroup, ShowConfig, ShowMes};
use laterna_core::show::routing::route::Route;
use laterna_core::show::routing::surface::Surface;
use laterna_core::FrameRate;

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
    fn save_routes(&self, routes: &[Route], surfaces: &[Surface]) -> Result<(), String> {
        write::save_routes(&self.file(), routes, surfaces)
    }
    fn save_for_restart(&self, routes: &[Route], surfaces: &[Surface], frame_rate: Option<FrameRate>, mes: Option<&[MeEdit]>) -> Result<Vec<(MeName, MeName)>, String> {
        write::save_for_restart(&self.file(), routes, surfaces, frame_rate, mes)
    }
    fn add_group(&self, group: &NewGroup) -> Result<(), String> {
        write::save_group(&self.file(), group)
    }
    fn take_back(&self) -> Result<bool, String> {
        write::take_back(&self.file())
    }
}
