//! `FolderTimelines`: laterna-core's `TimelineStore` with a `timeline.json` in each timeline's folder.

use std::path::{Path, PathBuf};

use laterna_core::ports::TimelineStore;
use laterna_core::show::timeline::{is_song, Timeline};
use serde_json::Value;

use crate::delayed_writer::DelayedWriter;
use crate::sound_files::sound_file;
use crate::write_json;

/// The timelines' files, by their paths.
pub struct FolderTimelines {
    writer: DelayedWriter<Timeline>,
}

impl FolderTimelines {
    #[allow(clippy::new_without_default)] // (it starts a thread)
    pub fn new() -> FolderTimelines {
        FolderTimelines { writer: DelayedWriter::start("timelines", Timeline::to_json) }
    }
}

impl TimelineStore for FolderTimelines {
    /// An empty file, or `{}`, is an empty timeline: one can be made by hand.
    fn load(&self, file: &Path) -> Result<Timeline, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
        if text.trim().is_empty() {
            return Ok(Timeline::default());
        }
        let json: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", file.display(), e))?;
        if json.as_object().is_some_and(|fields| fields.is_empty()) {
            return Ok(Timeline::default());
        }
        Timeline::from_json(&json).map_err(|e| format!("{}: {}", file.display(), e))
    }

    fn create(&self, file: &Path) -> Result<(), String> {
        let folder = file.parent().ok_or("no folder")?;
        // (fails when it is there: a scene's folder is never taken over)
        std::fs::create_dir(folder).map_err(|e| format!("{}: {}", folder.display(), e))?;
        write_json(file, &Timeline::default().to_json())
    }

    fn save(&self, file: &Path, timeline: &Timeline) {
        self.writer.save(file.to_path_buf(), timeline.clone());
    }

    fn songs(&self, file: &Path) -> Vec<PathBuf> {
        let Some(files) = file.parent().and_then(|folder| std::fs::read_dir(folder).ok()) else { return vec![] };
        let hidden = |path: &PathBuf| path.file_name().is_none_or(|name| name.to_string_lossy().starts_with('.'));
        let mut songs: Vec<PathBuf> = files.flatten().map(|entry| entry.path()).filter(|path| is_song(path) && !hidden(path) && path.is_file()).collect();
        songs.sort();
        songs
    }

    fn linked_song(&self, folder: &Path, below: &str) -> Option<PathBuf> {
        sound_file(folder, below)
    }

    fn flush(&self) {
        self.writer.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::show::timeline::TimelineEdit;
    use serde_json::json;

    fn with_clip(start: f64) -> Timeline {
        let edits: Vec<TimelineEdit> = serde_json::from_value(json!([{"do": "putClip", "target": {"me": "A"}, "clip": {"id": 1, "start": start, "length": 8, "scene": "g/a"}}])).unwrap();
        Timeline::default().edited(edits).unwrap()
    }

    #[test]
    fn two_timelines_kept() {
        let root = tempfile::tempdir().unwrap();
        let (a, b) = (root.path().join("a.json"), root.path().join("b.json"));
        let store = FolderTimelines::new();
        store.save(&a, &with_clip(0.0));
        store.save(&b, &with_clip(1.0));
        store.save(&a, &with_clip(2.0));
        store.flush();
        assert_eq!((store.load(&a), store.load(&b)), (Ok(with_clip(2.0)), Ok(with_clip(1.0))));
        store.save(&b, &with_clip(3.0));
        drop(store);
        assert_eq!(FolderTimelines::new().load(&b), Ok(with_clip(3.0)), "dropping it writes what is left");
    }

    #[test]
    fn a_new_one_has_a_folder_of_its_own() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("evening").join("timeline.json");
        let store = FolderTimelines::new();
        store.create(&file).unwrap();
        assert_eq!(store.load(&file), Ok(Timeline::default()));
        assert!(store.create(&file).is_err(), "the folder is there already");
        assert!(store.create(&root.path().join("none/x/timeline.json")).is_err(), "the group's folder is not made");
    }

    #[test]
    fn the_songs_beside_it() {
        let root = tempfile::tempdir().unwrap();
        for name in ["timeline.json", "b.WAV", "a.mp3", "a.txt", ".c.wav"] {
            std::fs::write(root.path().join(name), "").unwrap();
        }
        std::fs::create_dir(root.path().join("d.wav")).unwrap();
        let songs = FolderTimelines::new().songs(&root.path().join("timeline.json"));
        assert_eq!(songs, [root.path().join("a.mp3"), root.path().join("b.WAV")]);
    }

    #[test]
    fn empty_and_broken_files() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("timeline.json");
        let store = FolderTimelines::new();
        let load = |text: &str| {
            std::fs::write(&file, text).unwrap();
            store.load(&file)
        };
        assert_eq!((load(""), load("{}")), (Ok(Timeline::default()), Ok(Timeline::default())));
        assert!(load("{\"version\": 1, ").unwrap_err().contains("timeline.json"));
        assert!(load("{\"version\": 9}").unwrap_err().contains("version 9"));
        assert!(store.load(&root.path().join("none.json")).is_err());
    }
}
