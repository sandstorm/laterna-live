//! Sound files from the page into a timeline's folder, or into the show's folder of music.

use std::fs::File;
use std::io::{copy, Read};
use std::path::{Path, PathBuf};

use laterna_core::api::snapshot::Snapshot;
use laterna_core::api::song_view::SongOwner;
use laterna_core::show::state::MUSIC_FOLDER;
use laterna_core::show::timeline::is_song;

/// The largest sound file the page may send: an hour of WAV.
const MAX_SONG: u64 = 1 << 30;

/// The folder for `owner`'s sound files in the show at `root`: a timeline's own, or the music player's (made for the first).
pub(crate) fn folder(root: &Path, snapshot: &Snapshot, owner: &SongOwner) -> Result<PathBuf, String> {
    let SongOwner::Timeline(scene) = owner else {
        let folder = root.join(MUSIC_FOLDER);
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {}", folder.display(), e))?;
        return Ok(folder);
    };
    // (only a timeline's: nothing is written elsewhere)
    let is_timeline = snapshot.timelines.iter().any(|view| view.scene == *scene);
    let file = snapshot.scenes.iter().find(|other| is_timeline && other.id == scene.as_str()).map(|scene| &scene.file);
    file.and_then(|file| file.parent()).map(Path::to_path_buf).ok_or_else(|| format!("there is no timeline {}", scene.as_str()))
}

/// Writes the `sound` called `name` into `folder` (the name made safe; another file of that name stays, this one gets a
/// number); returns its name there. Whether it can be played is found out when it is read.
pub(crate) fn add(folder: &Path, name: &str, sound: impl Read) -> Result<String, String> {
    let (stem, extension) = safe_name(name)?;
    let wrong = |e: std::io::Error| format!("{}: {}", name, e);
    // (hidden until it is complete: nobody reads a half one)
    let part = tempfile::Builder::new().prefix(".upload-").tempfile_in(folder).map_err(wrong)?;
    let mut to = part.as_file();
    if copy(&mut sound.take(MAX_SONG + 1), &mut to).map_err(wrong)? > MAX_SONG {
        return Err(format!("{}: larger than {} MB", name, MAX_SONG >> 20));
    }
    let numbered = |k: u32| if k == 1 { format!("{stem}.{extension}") } else { format!("{stem}-{k}.{extension}") };
    let is_free = |file: &String| !folder.join(file).exists() || same(&folder.join(file), part.path());
    let file = (1..).map(numbered).find(is_free).ok_or("no name is free")?;
    part.persist(folder.join(&file)).map_err(|e| wrong(e.error))?;
    Ok(file)
}

/// The stem and extension of a sound file's `name`, without what a file name should not have.
fn safe_name(name: &str) -> Result<(String, String), String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let safe: String = last.chars().map(|c| if c.is_alphanumeric() || " -_.()&+".contains(c) { c } else { '-' }).collect();
    let safe = safe.trim_start_matches('.').trim();
    match safe.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && is_song(Path::new(safe)) => Ok((stem.to_string(), extension.to_lowercase())),
        _ => Err(format!("{}: not a sound file (wav, aiff, mp3, flac, m4a, ogg)", name)),
    }
}

/// The two files are the same, byte for byte.
fn same(a: &Path, b: &Path) -> bool {
    let bytes = |path: &Path| Some(std::io::BufReader::new(File::open(path).ok()?).bytes().map_while(Result::ok));
    let as_long = || Some(a.metadata().ok()?.len() == b.metadata().ok()?.len());
    as_long() == Some(true) && bytes(a).zip(bytes(b)).is_some_and(|(a, b)| a.eq(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_has_a_folder_of_its_own() {
        let show = tempfile::tempdir().unwrap();
        let folder = |owner| folder(show.path(), &Snapshot::default(), &owner);
        assert_eq!(folder(SongOwner::Music), Ok(show.path().join("music")));
        assert!(show.path().join("music").is_dir());
        assert!(folder(SongOwner::Timeline("g/none".into())).unwrap_err().contains("no timeline"));
    }

    #[test]
    fn files_of_the_page() {
        let folder = tempfile::tempdir().unwrap();
        let add = |name: &str, sound: &str| add(folder.path(), name, sound.as_bytes());
        assert_eq!(add("../../My Song (live).MP3", "one"), Ok("My Song (live).mp3".into()));
        assert_eq!(add("My Song (live).mp3", "one"), Ok("My Song (live).mp3".into()), "the same file again");
        assert_eq!(add("My Song (live).mp3", "two"), Ok("My Song (live)-2.mp3".into()), "nothing is overwritten");
        for name in ["", ".mp3", "timeline.json", "a.mp3/..", "x.wav.exe"] {
            assert!(add(name, "x").is_err(), "{name:?}");
        }
        let mut there: Vec<String> = std::fs::read_dir(folder.path()).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        there.sort();
        assert_eq!(there, ["My Song (live)-2.mp3", "My Song (live).mp3"], "no part of an upload stays");
        assert_eq!(std::fs::read_to_string(folder.path().join("My Song (live).mp3")).unwrap(), "one");
    }
}
