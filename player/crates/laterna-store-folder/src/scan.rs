//! `scan`: the scenes of a show, found in its group folders.

use std::path::{Path, PathBuf};

use laterna_core::show::catalog::Scene;
use laterna_core::show::config::Group;
use laterna_show_types::ids::SceneId;

/// The scenes of the groups: each group's subfolders that `source_file` finds a file in (the caller decides what
/// counts, e.g. patch.json, image.glsl, *.fs), sorted by name, the groups in order. An id is the folder relative to
/// `root`, '/'-separated.
pub fn scan(root: &Path, groups: &[Group], source_file: impl Fn(&Path) -> Option<PathBuf>) -> Result<Vec<Scene>, String> {
    let mut scenes = vec![];
    for (group_index, group) in groups.iter().enumerate() {
        let entries = std::fs::read_dir(&group.folder).map_err(|e| format!("{}: {}", group.folder.display(), e))?;
        let mut in_group: Vec<Scene> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter_map(|folder| {
                let file = source_file(&folder)?;
                Some(Scene { id: scene_id(root, &folder), name: folder_name(&folder), group: group_index, file })
            })
            .collect();
        in_group.sort_by_key(|scene| scene.name.to_lowercase());
        scenes.extend(in_group);
    }
    Ok(scenes)
}

fn folder_name(folder: &Path) -> String {
    folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The folder relative to `root`, '/'-separated on every system.
fn scene_id(root: &Path, folder: &Path) -> SceneId {
    let relative = folder.strip_prefix(root).unwrap_or(folder);
    let parts: Vec<String> = relative.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    SceneId(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch_json(p: &Path) -> Option<PathBuf> {
        Some(p.join("patch.json")).filter(|f| f.is_file())
    }

    fn group(name: &str, folder: PathBuf) -> Group {
        Group { name: name.into(), folder, auto_restart: None }
    }

    #[test]
    fn scenes_by_group_and_name() {
        let root = tempfile::tempdir().unwrap();
        for p in ["bg/02-b", "bg/01-a", "lt/03-lt-x"] {
            std::fs::create_dir_all(root.path().join(p)).unwrap();
            std::fs::write(root.path().join(p).join("patch.json"), "{}").unwrap();
        }
        std::fs::create_dir_all(root.path().join("bg/empty")).unwrap();
        let groups = [group("bg", root.path().join("bg")), group("lt", root.path().join("lt"))];
        let s = scan(root.path(), &groups, patch_json).unwrap();
        assert_eq!(s.iter().map(|e| (e.id.as_str(), e.group)).collect::<Vec<_>>(), [("bg/01-a", 0), ("bg/02-b", 0), ("lt/03-lt-x", 1)]);
        assert!(scan(root.path(), &[group("x", root.path().join("nope"))], patch_json).is_err());
    }
}
