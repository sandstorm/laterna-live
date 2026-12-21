//! The sound files in a folder somewhere on this computer: to choose from, and one of them by its path in there.

use std::path::{Path, PathBuf};

use laterna_core::show::timeline::is_song;

/// The most files that are named.
const MOST_FILES: usize = 5000;
/// The most entries that are looked at: a disk linked by mistake does not keep anybody waiting.
const MOST_ENTRIES: usize = 100_000;
/// Folders in folders.
const DEEPEST: usize = 6;

/// The sound files in `folder` and the folders in it, their paths from there with `/`, sorted. None: there is no such folder.
/// Nothing hidden, and no link (it may lead anywhere).
pub fn sound_files(folder: &Path) -> Option<Vec<String>> {
    std::fs::read_dir(folder).ok()?;
    let (mut found, mut entries) = (vec![], 0);
    let mut open = std::collections::VecDeque::from([(folder.to_path_buf(), String::new(), 0)]);
    'folders: while let Some((folder, below, depth)) = open.pop_front() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            entries += 1;
            if found.len() >= MOST_FILES || entries > MOST_ENTRIES {
                break 'folders;
            }
            let (Ok(name), Ok(kind)) = (entry.file_name().into_string(), entry.file_type()) else { continue };
            if name.starts_with('.') {
                continue;
            }
            if kind.is_dir() && depth < DEEPEST {
                open.push_back((entry.path(), format!("{below}{name}/"), depth + 1));
            } else if kind.is_file() && is_song(Path::new(&name)) {
                found.push(format!("{below}{name}"));
            }
        }
    }
    found.sort_by_key(|file| file.to_lowercase());
    Some(found)
}

/// The sound file at `below` in `folder`. None: it is not there, or a link leads out of the folder.
pub(crate) fn sound_file(folder: &Path, below: &str) -> Option<PathBuf> {
    let folder = folder.canonicalize().ok()?;
    folder.join(below).canonicalize().ok().filter(|file| file.starts_with(&folder) && file.is_file() && is_song(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sound_files_of_the_folder() {
        let root = tempfile::tempdir().unwrap();
        for file in ["set/b.mp3", "set/A.wav", "set/late/c.flac", "set/letter.txt", "set/.d.mp3", "set/.trash/e.mp3", "private/f.mp3"] {
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        let set = root.path().join("set");
        std::os::unix::fs::symlink(root.path().join("private"), set.join("out")).unwrap();
        assert_eq!(sound_files(&set).unwrap(), ["A.wav", "b.mp3", "late/c.flac"]);
        assert_eq!(sound_files(&root.path().join("none")), None);
        assert!(sound_file(&set, "late/c.flac").unwrap().ends_with("set/late/c.flac"));
        for wrong in ["none.mp3", "letter.txt", "late", "../private/f.mp3", "out/f.mp3"] {
            assert_eq!(sound_file(&set, wrong), None, "{wrong}");
        }
    }
}
