//! The sound files of the timelines and the music player, looked for on a thread of their own: a slow disk (a network folder,
//! a drive waking up) never holds up the desk's commands. The desk says where to look (`SongSearch`, taken without the disk);
//! the thread looks, the newest search only, and hands what it found to `Songs`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

use laterna_core::api::command::SceneId;
use laterna_core::api::song_view::SongOwner;
use laterna_core::ports::TimelineStore;
use laterna_core::show::state::{linked_file, SongFolders, MUSIC_FOLDER};

use crate::show::songs::{SongPlace, Songs};

/// Where the sound files are looked for.
pub(super) struct SongSearch {
    /// the show's folder (its folder of music is in it)
    pub(super) show: PathBuf,
    pub(super) folders: SongFolders,
    pub(super) timelines: Vec<TimelineSearch>,
    /// the music player's playlist, by file
    pub(super) music: Vec<String>,
}

/// A timeline's sound files: those beside its file, and the linked ones it has.
pub(super) struct TimelineSearch {
    pub(super) scene: SceneId,
    pub(super) file: PathBuf,
    /// the linked files it uses, used since the show started, or that were chosen for it
    pub(super) linked: BTreeSet<String>,
    /// ... of them, those it uses now: kept also when their folder is not linked any more
    pub(super) used: BTreeSet<String>,
}

impl SongSearch {
    /// What each owner can use, as the disk has it now.
    pub(super) fn places(&self, store: &dyn TimelineStore) -> Vec<(SongOwner, Vec<SongPlace>)> {
        let timelines = self.timelines.iter().map(|timeline| (SongOwner::Timeline(timeline.scene.clone()), timeline.places(&self.folders, store)));
        let music = self.music.iter().map(|file| {
            let path = match linked_file(file) {
                Some((folder, below)) => self.folders.find(folder).and_then(|folder| store.linked_song(folder, below)),
                None => store.linked_song(&self.show.join(MUSIC_FOLDER), file),
            };
            SongPlace { name: file.clone(), path }
        });
        timelines.chain([(SongOwner::Music, music.collect())]).collect()
    }
}

impl TimelineSearch {
    fn places(&self, folders: &SongFolders, store: &dyn TimelineStore) -> Vec<SongPlace> {
        let linked = |name: &String| {
            let (folder, below) = linked_file(name)?;
            let folder = folders.find(folder);
            let path = folder.and_then(|folder| store.linked_song(folder, below));
            (folder.is_some() || self.used.contains(name)).then(|| SongPlace { name: name.clone(), path })
        };
        store.songs(&self.file).into_iter().filter_map(SongPlace::beside).chain(self.linked.iter().filter_map(linked)).collect()
    }
}

/// The thread that looks. It ends with the desk (its last search may still be looked at).
pub(super) struct SongFinder {
    searches: Sender<SongSearch>,
}

impl SongFinder {
    pub(super) fn start(store: Arc<dyn TimelineStore>, songs: Arc<Songs>) -> SongFinder {
        let (searches, inbox) = channel::<SongSearch>();
        let looks = move || {
            while let Ok(mut search) = inbox.recv() {
                // (what was asked meanwhile is newer: the older ones are not worth the disk)
                while let Ok(newer) = inbox.try_recv() {
                    search = newer;
                }
                songs.set_files(search.places(&*store));
            }
        };
        if let Err(e) = std::thread::Builder::new().name("song finder".into()).spawn(looks) {
            log::error!("the sound files are not looked for: {}", e);
        }
        SongFinder { searches }
    }

    /// Looks again, soon.
    pub(super) fn find(&self, search: SongSearch) {
        let _ = self.searches.send(search);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};

    use laterna_core::show::timeline::Timeline;
    use parking_lot::Mutex;

    use super::*;

    /// A disk that answers only when the test lets it: each look waits for one word on `go`.
    struct SlowDisk {
        go: Mutex<Receiver<()>>,
    }

    impl TimelineStore for SlowDisk {
        fn load(&self, _: &Path) -> Result<Timeline, String> {
            Ok(Timeline::default())
        }
        fn create(&self, _: &Path) -> Result<(), String> {
            Ok(())
        }
        fn save(&self, _: &Path, _: &Timeline) {}
        fn songs(&self, _: &Path) -> Vec<PathBuf> {
            vec![]
        }
        fn linked_song(&self, folder: &Path, below: &str) -> Option<PathBuf> {
            self.go.lock().recv().ok()?;
            Some(folder.join(below))
        }
    }

    fn search(files: &[&str]) -> SongSearch {
        SongSearch { show: "/show".into(), folders: SongFolders::default(), timelines: vec![], music: files.iter().map(|file| file.to_string()).collect() }
    }

    /// Asking returns at once while the disk hangs; of what was asked meanwhile only the newest is looked for.
    #[test]
    fn a_slow_disk_holds_up_nobody() {
        let (go, waits) = channel();
        let songs = Arc::new(Songs::default());
        let finder = SongFinder::start(Arc::new(SlowDisk { go: Mutex::new(waits) }), songs.clone());
        let asked = Instant::now();
        finder.find(search(&["a.mp3"]));
        finder.find(search(&["b.mp3"]));
        finder.find(search(&["c.mp3"]));
        assert!(asked.elapsed() < Duration::from_millis(100), "the disk was waited for");
        let names = || songs.view().into_iter().map(|song| song.file).collect::<Vec<_>>();
        let end = Instant::now() + Duration::from_secs(10);
        for _ in 0..2 {
            let _ = go.send(());
        }
        while names() != ["c.mp3"] {
            assert!(Instant::now() < end, "found: {:?}", names());
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
