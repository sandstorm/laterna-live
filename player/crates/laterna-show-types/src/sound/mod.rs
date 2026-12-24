//! How a song names what it is heard on (`ChannelOutputs`), and the file it is when that lies in a linked folder
//! (`linked_file`).

use serde::{Deserialize, Serialize};

/// An output's number, its own within the show: songs name it, so that it can be renamed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SoundOutputId(pub u32);

/// Per channel of a file, the outputs it is heard on.
pub type ChannelOutputs = Vec<Vec<SoundOutputId>>;

/// A linked file as a song names it: the folder's name and the path in there. None: a file beside the timeline, or one that
/// would lie outside the folder.
pub fn linked_file(file: &str) -> Option<(&str, &str)> {
    let (folder, below) = file.split_once('/')?;
    let plain = |part: &str| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', '\0']);
    (plain(folder) && below.split('/').all(plain)).then_some((folder, below))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_linked_files() {
        assert_eq!(linked_file("set/a.mp3"), Some(("set", "a.mp3")));
        assert_eq!(linked_file("set/late/a b.mp3"), Some(("set", "late/a b.mp3")));
        for outside in ["a.mp3", "set/", "/etc/a.mp3", "set/../a.mp3", "../a.mp3", "set//a.mp3", "set/..\\a.mp3", "./a.mp3"] {
            assert_eq!(linked_file(outside), None, "{outside}");
        }
    }
}
