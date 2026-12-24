//! `FolderStore`: the show's state as laterna-core's `Store`, written a little after it changed (`DelayedWriter`).

use std::path::PathBuf;

use laterna_core::ports::Store;
use laterna_core::show::state::ShowState;

use crate::delayed_writer::DelayedWriter;
use crate::state_file::{load, STATE};

/// The state of the show in `root`.
pub struct FolderStore {
    root: PathBuf,
    /// None: it keeps nothing (`for_measuring`)
    writer: Option<DelayedWriter<ShowState>>,
}

impl FolderStore {
    pub fn open(root: PathBuf) -> FolderStore {
        FolderStore { root, writer: Some(DelayedWriter::start("state", ShowState::to_json)) }
    }

    /// For a measuring run: the state as it is, but nothing on the MEs, and nothing it does is kept.
    pub fn for_measuring(root: PathBuf) -> FolderStore {
        FolderStore { root, writer: None }
    }
}

impl Store for FolderStore {
    fn load(&self) -> Result<ShowState, String> {
        let state = load(&self.root);
        Ok(if self.writer.is_some() { state } else { state.without_programs() })
    }

    fn save(&self, state: &ShowState) {
        if let Some(writer) = &self.writer {
            writer.save(self.root.join(STATE), state.clone());
        }
    }

    fn flush(&self) {
        if let Some(writer) = &self.writer {
            writer.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delayed_writer::{AT_MOST, QUIET};
    use laterna_show_types::ids::SceneId;
    use laterna_core::show::brightness::Brightness;
    use laterna_core::show::state::{Arrangement, OnAir};
    use serde_json::{json, Value};
    use std::path::Path;
    use std::time::{Duration, Instant};

    fn read(f: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
    }

    /// Saves from several threads: written once things are quiet, whole at any time, the last one; no temporary file
    /// stays. Dropping the store writes what is left.
    #[test]
    fn saved_whole_and_later() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path().to_path_buf();
        let file = r.join(STATE);
        let store = FolderStore::open(r.clone());
        let state = |o: String| ShowState::default().with_arrangement(Arrangement { order: vec![SceneId(o)], ..Default::default() });
        store.save(&state("first".into()));
        assert!(!file.exists(), "not at once");
        std::thread::sleep(QUIET + Duration::from_millis(300));
        assert_eq!(read(&file)["arrangement"]["order"], json!(["first"]), "once quiet");
        std::thread::scope(|s| {
            for t in 0..4 {
                let (store, file) = (&store, &file);
                s.spawn(move || {
                    for k in 0..50 {
                        store.save(&state(format!("{}-{}", t, k)));
                        read(file);
                    }
                });
            }
        });
        store.save(&state("last".into()));
        store.flush();
        assert_eq!(read(&file)["arrangement"]["order"], json!(["last"]));
        store.save(&state("at the end".into()));
        drop(store);
        assert_eq!(read(&file)["arrangement"]["order"], json!(["at the end"]));
        let left: Vec<_> = std::fs::read_dir(&r).unwrap().flatten().map(|d| d.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".tmp")).collect();
        assert!(left.is_empty(), "{:?}", left);
    }

    /// A measuring run starts with nothing on the MEs, all else as it was, and leaves the file as it is.
    #[test]
    fn measuring_keeps_nothing() {
        let root = tempfile::tempdir().unwrap();
        let on_air = OnAir { program: Some("g/a".into()), preview: Some("g/b".into()) };
        let left = ShowState::default().with_selected(Some("g/a".into())).with_on_air(&"A".into(), |me| me.with_on_air(on_air).with_brightness(Brightness::new(0.5)));
        let store = FolderStore::open(root.path().to_path_buf());
        store.save(&left);
        store.flush();
        let before = read(&root.path().join(STATE));
        let measuring = FolderStore::for_measuring(root.path().to_path_buf());
        let state = measuring.load().unwrap();
        assert_eq!((state.on_air(&"A".into()).on_air(), state.on_air(&"A".into()).brightness, state.selected()), (None, Brightness::new(0.5), Some(&"g/a".into())));
        measuring.save(&ShowState::default());
        measuring.flush();
        drop(measuring);
        assert_eq!(read(&root.path().join(STATE)), before);
        assert_eq!(store.load().unwrap(), left);
    }

    /// Changes that never pause are written all the same.
    #[test]
    fn written_while_changing() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join(STATE);
        let store = FolderStore::open(root.path().to_path_buf());
        let t = Instant::now();
        while !file.exists() && t.elapsed() < AT_MOST * 2 {
            store.save(&ShowState::default().with_selected(Some(SceneId(format!("{:?}", t.elapsed())))));
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(file.exists());
    }
}
