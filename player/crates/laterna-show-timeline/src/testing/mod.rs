//! For tests of what uses timelines: `MemoryTimelines`, a `TimelineStore` that keeps the timelines in memory.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use parking_lot::Mutex;

use crate::api::TimelineStore;
use crate::timeline::Timeline;

/// A file nobody saved is an empty timeline.
#[derive(Default)]
pub struct MemoryTimelines {
    saved: Mutex<BTreeMap<PathBuf, Timeline>>,
    broken: Mutex<BTreeSet<PathBuf>>,
}

impl MemoryTimelines {
    /// What was last saved as `file`.
    pub fn saved(&self, file: impl AsRef<Path>) -> Option<Timeline> {
        self.saved.lock().get(file.as_ref()).cloned()
    }

    /// `file` cannot be read from now on.
    pub fn break_file(&self, file: impl Into<PathBuf>) {
        self.broken.lock().insert(file.into());
    }

    /// `file` can be read again (somebody repaired it).
    pub fn repair_file(&self, file: impl AsRef<Path>) {
        self.broken.lock().remove(file.as_ref());
    }
}

impl TimelineStore for MemoryTimelines {
    fn load(&self, file: &Path) -> Result<Timeline, String> {
        match self.broken.lock().contains(file) {
            true => Err("broken".into()),
            false => Ok(self.saved(file).unwrap_or_default()),
        }
    }
    fn create(&self, file: &Path) -> Result<(), String> {
        if self.saved(file).is_some() {
            return Err("it is there already".into());
        }
        self.save(file, &Timeline::default());
        Ok(())
    }
    fn songs(&self, _file: &Path) -> Vec<PathBuf> {
        vec![]
    }
    /// Every file is there, but for `none.mp3`.
    fn linked_song(&self, folder: &Path, below: &str) -> Option<PathBuf> {
        Some(folder.join(below)).filter(|file| !file.ends_with("none.mp3"))
    }
    fn save(&self, file: &Path, timeline: &Timeline) {
        self.saved.lock().insert(file.to_path_buf(), timeline.clone());
    }
}
