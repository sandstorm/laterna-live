//! `ShowFolder`: what the server asks about the show's folder and the others there are. The binary knows the disk; the
//! server only shows what it is told.

use std::path::{Path, PathBuf};

use laterna_core::show::config::MeName;

pub trait ShowFolder: Send + Sync {
    fn files(&self) -> ShowFiles;
    /// The folders in the show's with scenes in them, and how many; those in the show too.
    fn folders_with_scenes(&self) -> Vec<(String, usize)>;
    /// The other shows beside this one.
    fn shows_beside(&self) -> Vec<PathBuf>;
    /// The show in `folder`, a path as a person types it. Err: there is none, or it would not start.
    fn find_show(&self, folder: &str) -> Result<FoundShow, String>;
    /// A folder with sound files, a path as a person types it, as a whole path. None: there is none, or it has none.
    fn find_song_folder(&self, folder: &str) -> Option<PathBuf>;
    /// The sound files in `folder`, their paths from there (None: it is not there).
    fn sound_files(&self, folder: &Path) -> Option<Vec<String>>;
    /// The show in `folder` (as `find_show` gives it) from now on: this one ends, every output closes.
    fn open_show(&self, folder: &Path);
    /// What this start says once on the page: why the last change of the show was taken back, or that it restarted after a crash.
    fn note(&self) -> Option<String>;
}

/// Where the running show keeps its files.
pub struct ShowFiles {
    pub folder: PathBuf,
    /// show.json; None: a plain folder of scenes
    pub config: Option<PathBuf>,
    pub state: PathBuf,
    /// this run's log; None: it could not be written
    pub log: Option<PathBuf>,
}

/// A show that can be opened.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundShow {
    pub folder: PathBuf,
    pub mes: Vec<MeName>,
    pub scenes: usize,
}
