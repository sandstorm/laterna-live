//! Where a show keeps its files, and what there is on the disk to choose from: other shows, other folders of scenes.
//! Only folders that hold a show or scenes are ever named.

use std::path::{Path, PathBuf};

use crate::state_file::STATE;

/// The show's configuration; None: a plain folder of scenes, without one.
pub fn config_file(root: &Path) -> Option<PathBuf> {
    Some(root.join("show.json")).filter(|file| file.is_file())
}

/// Where the show's state is kept (there once something changed).
pub fn state_file(root: &Path) -> PathBuf {
    root.join(STATE)
}

/// The other folders with a show.json beside the show in `root`, by name.
pub fn shows_beside(root: &Path) -> Vec<PathBuf> {
    let Some(parent) = root.parent() else { return vec![] };
    folders(parent).into_iter().filter(|folder| folder != root && config_file(folder).is_some()).collect()
}

/// The folders in `root` with scenes in them, by name, and how many (`source_file` as for `scan`).
pub fn folders_with_scenes(root: &Path, source_file: impl Fn(&Path) -> Option<PathBuf>) -> Vec<(String, usize)> {
    let named = |folder: PathBuf| {
        let scenes = folders(&folder).iter().filter(|scene| source_file(scene).is_some()).count();
        Some((folder.file_name()?.to_str()?.to_string(), scenes)).filter(|_| scenes > 0)
    };
    folders(root).into_iter().filter_map(named).collect()
}

/// The folders in `folder` that are not hidden, by name.
fn folders(folder: &Path) -> Vec<PathBuf> {
    let hidden = |path: &Path| path.file_name().is_none_or(|name| name.to_string_lossy().starts_with('.'));
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| !hidden(path) && path.is_dir()).collect();
    found.sort_by_key(|path| path.file_name().map(|name| name.to_string_lossy().to_lowercase()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shows_and_scenes_are_named() {
        let shows = tempfile::tempdir().unwrap();
        let file = |path: &str| {
            let path = shows.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "{}").unwrap();
        };
        for path in ["b/show.json", "a/show.json", "c/show.json", "private/letter.txt", ".trash/show.json", "b/led/1/patch.json", "b/led/2/patch.json", "b/images/x.png", "b/led/notes/x.txt"] {
            file(path);
        }
        let here = shows.path().join("b");
        assert_eq!(shows_beside(&here), [shows.path().join("a"), shows.path().join("c")]);
        let patch = |dir: &Path| Some(dir.join("patch.json")).filter(|file| file.is_file());
        assert_eq!(folders_with_scenes(&here, patch), [("led".to_string(), 2)]);
        assert!(config_file(&here).is_some() && config_file(&here.join("led")).is_none());
    }
}
