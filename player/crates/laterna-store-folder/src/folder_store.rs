//! `FolderStore`: the show's state as laterna-core's `Store`, written a little after it changed (`DelayedWriter`).

use std::path::PathBuf;

use laterna_core::ports::Store;
use laterna_core::show::state::ShowState;

use crate::delayed_writer::DelayedWriter;
use crate::state_file::{load, STATE};

/// The state of the show in `root`.
pub struct FolderStore {
    root: PathBuf,
    writer: DelayedWriter<ShowState>,
}

impl FolderStore {
    pub fn open(root: PathBuf) -> FolderStore {
        FolderStore { root, writer: DelayedWriter::start("state", ShowState::to_json) }
    }
}

impl Store for FolderStore {
    fn load(&self) -> Result<ShowState, String> {
        Ok(load(&self.root))
    }

    fn save(&self, state: &ShowState) {
        self.writer.save(self.root.join(STATE), state.clone());
    }

    fn flush(&self) {
        self.writer.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delayed_writer::{AT_MOST, QUIET};
    use laterna_core::api::command::SceneId;
    use laterna_core::show::state::Arrangement;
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
