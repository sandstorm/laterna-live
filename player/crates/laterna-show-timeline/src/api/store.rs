//! `TimelineStore`: the port where the timelines are kept (`testing::MemoryTimelines` keeps them in memory).

use std::path::{Path, PathBuf};

use crate::timeline::Timeline;

/// The show's timelines, each in the file its scene shows (`Scene::file`).
pub trait TimelineStore: Send + Sync {
    fn load(&self, file: &Path) -> Result<Timeline, String>;
    /// An empty timeline as `file`, written when this returns, in a folder of its own that is not there yet.
    fn create(&self, file: &Path) -> Result<(), String>;
    /// Keeps `timeline` as `file`. Returns at once, as `Store::save` does.
    fn save(&self, file: &Path, timeline: &Timeline);
    /// The sound files beside `file`, by name: its songs name one of them.
    fn songs(&self, file: &Path) -> Vec<PathBuf>;
    /// The sound file at `below` in `folder`, a linked one or the show's folder of music (None: it is not there, or not in the folder).
    fn linked_song(&self, folder: &Path, below: &str) -> Option<PathBuf>;
    /// Returns once everything given to `save` is kept (quitting).
    fn flush(&self) {}
}
