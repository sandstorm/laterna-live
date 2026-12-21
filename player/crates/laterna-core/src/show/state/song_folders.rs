//! `SongFolders`: folders with sound files anywhere on this computer that the show's timelines may use, without copying
//! them. A song names such a file `<the folder's name>/<its path in there>`: on another computer a folder of the same name
//! takes its place.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The linked folders, whole paths, each with a name of its own.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SongFolders(Vec<PathBuf>);

/// The name songs know a folder by (None: it has none, as `/`).
fn name_of(folder: &Path) -> Option<&str> {
    folder.file_name()?.to_str()
}

/// A linked file as a song names it: the folder's name and the path in there. None: a file beside the timeline, or one that
/// would lie outside the folder.
pub fn linked_file(file: &str) -> Option<(&str, &str)> {
    let (folder, below) = file.split_once('/')?;
    let plain = |part: &str| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', '\0']);
    (plain(folder) && below.split('/').all(plain)).then_some((folder, below))
}

impl SongFolders {
    /// With `folder` (a whole path) too. Err: it cannot be, and why.
    pub fn with(&self, folder: PathBuf) -> Result<SongFolders, String> {
        let name = name_of(&folder).filter(|_| folder.is_absolute()).ok_or("this folder cannot be linked")?;
        if self.0.contains(&folder) {
            return Err(format!("{} is linked already", name));
        }
        if self.find(name).is_some() {
            return Err(format!("another folder called {} is linked", name));
        }
        Ok(SongFolders(self.0.iter().cloned().chain([folder.clone()]).collect()))
    }

    /// Without the one called `name`.
    pub fn without(&self, name: &str) -> SongFolders {
        SongFolders(self.0.iter().filter(|folder| name_of(folder) != Some(name)).cloned().collect())
    }

    pub fn find(&self, name: &str) -> Option<&Path> {
        self.iter().find(|(other, _)| *other == name).map(|(_, folder)| folder)
    }

    /// Each folder's name and path.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Path)> {
        self.0.iter().filter_map(|folder| Some((name_of(folder)?, folder.as_path())))
    }

    /// Only whole paths, and of two with the same name the first (a file written by hand).
    pub(super) fn cleaned(self) -> SongFolders {
        self.0.into_iter().fold(SongFolders::default(), |folders, folder| folders.with(folder).unwrap_or(folders))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_once() {
        let folders = SongFolders::default().with("/music/set".into()).unwrap();
        assert!(folders.with("/other/set".into()).unwrap_err().contains("another folder called set"));
        assert!(folders.with("/music/set".into()).unwrap_err().contains("already"));
        assert!(folders.with("/".into()).is_err() && folders.with("music".into()).is_err());
        let two = folders.with("/music/late".into()).unwrap();
        assert_eq!((two.find("late"), two.without("set").find("set")), (Some(Path::new("/music/late")), None));
        let by_hand = SongFolders(vec!["/a/x".into(), "y".into(), "/b/x".into()]).cleaned();
        assert_eq!(by_hand, SongFolders(vec!["/a/x".into()]));
    }

    #[test]
    fn names_of_linked_files() {
        assert_eq!(linked_file("set/a.mp3"), Some(("set", "a.mp3")));
        assert_eq!(linked_file("set/late/a b.mp3"), Some(("set", "late/a b.mp3")));
        for outside in ["a.mp3", "set/", "/etc/a.mp3", "set/../a.mp3", "../a.mp3", "set//a.mp3", "set/..\\a.mp3", "./a.mp3"] {
            assert_eq!(linked_file(outside), None, "{outside}");
        }
    }
}
