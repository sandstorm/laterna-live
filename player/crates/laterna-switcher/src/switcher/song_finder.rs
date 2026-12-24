//! The sound files of the timelines and the music player, looked for on a thread of their own: a slow disk (a network folder,
//! a drive waking up) never holds up the desk's commands. The desk says where to look (`SongSearch`, taken without the disk);
//! the thread looks, the newest search only, and hands what it found to `Songs`. While a file is not found, it looks again now and
//! then: a disk may be mounted later.

use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

use laterna_core::api::song_view::SongOwner;
use laterna_show_timeline::TimelineStore;
use laterna_show_types::sound::linked_file;
use laterna_core::show::state::SongFolders;
use laterna_show_music::MUSIC_FOLDER;

use crate::playing::songs::{SongPlace, Songs};
use laterna_show_timeline::TimelineSearch;

/// While a file is not found, it is looked for again after this long.
pub(super) const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// Where the sound files are looked for.
pub(super) struct SongSearch {
    /// the show's folder (its folder of music is in it)
    pub(super) show: PathBuf,
    pub(super) folders: SongFolders,
    pub(super) timelines: Vec<TimelineSearch>,
    /// the music player's playlist, by file
    pub(super) music: Vec<String>,
}

impl SongSearch {
    /// What each owner can use, as the disk has it now.
    pub(super) fn places(&self, store: &dyn TimelineStore) -> Vec<(SongOwner, Vec<SongPlace>)> {
        let timelines = self.timelines.iter().map(|timeline| (SongOwner::Timeline(timeline.scene.clone()), places_of(timeline, &self.folders, store)));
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

/// The sound files a timeline can use: `search`, with the linked `folders`, as the disk has it now.
fn places_of(search: &TimelineSearch, folders: &SongFolders, store: &dyn TimelineStore) -> Vec<SongPlace> {
    let linked = |name: &String| {
        let (folder, below) = linked_file(name)?;
        let folder = folders.find(folder);
        let path = folder.and_then(|folder| store.linked_song(folder, below));
        (folder.is_some() || search.used.contains(name)).then(|| SongPlace { name: name.clone(), path })
    };
    store.songs(&search.file).into_iter().filter_map(SongPlace::beside).chain(search.linked.iter().filter_map(linked)).collect()
}

/// The thread that looks. It ends with the desk (its last search may still be looked at).
pub(super) struct SongFinder {
    searches: Sender<SongSearch>,
}

impl SongFinder {
    /// `again`: how long after a search that did not find every file it looks again.
    pub(super) fn start(store: Arc<dyn TimelineStore>, songs: Arc<Songs>, again: Duration) -> SongFinder {
        let (searches, inbox) = channel::<SongSearch>();
        let looks = move || {
            let mut not_all_found: Option<SongSearch> = None;
            loop {
                let asked = match &not_all_found {
                    Some(_) => inbox.recv_timeout(again),
                    None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                let mut search = match asked {
                    Ok(search) => search,
                    Err(RecvTimeoutError::Timeout) => match not_all_found.take() {
                        Some(search) => search,
                        None => continue,
                    },
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                // (what was asked meanwhile is newer: the older ones are not worth the disk)
                while let Ok(newer) = inbox.try_recv() {
                    search = newer;
                }
                let places = search.places(&*store);
                let missing = places.iter().any(|(_, places)| places.iter().any(|place| place.path.is_none()));
                songs.set_files(places);
                not_all_found = missing.then_some(search);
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
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::Receiver;

    use laterna_core::api::song_view::SongFileState;
    use std::time::{Duration, Instant};

    use laterna_show_timeline::Timeline;
    use laterna_show_timeline::testing::MemoryTimelines;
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

    #[test]
    fn files_of_linked_folders() {
        let folders = SongFolders::default().with("/music/set".into()).unwrap();
        let songs = |linked: &[&str], used: &[&str], folders: &SongFolders| {
            let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
            let timeline = TimelineSearch { scene: "g/show".into(), file: "g/show".into(), linked: names(linked), used: names(used) };
            let search = SongSearch { show: "/show".into(), folders: folders.clone(), timelines: vec![timeline], music: vec![] };
            let (_, songs) = search.places(&MemoryTimelines::default()).into_iter().find(|(owner, _)| *owner == SongOwner::Timeline("g/show".into())).unwrap();
            songs.into_iter().map(|song| (song.name, song.path)).collect::<Vec<_>>()
        };
        let found = |name: &str| (name.to_string(), Some(PathBuf::from("/music").join(name)));
        let linked = ["set/a.mp3", "set/late/b.mp3", "set/none.mp3"];
        assert_eq!(songs(&linked, &["set/none.mp3"], &folders), [found("set/a.mp3"), found("set/late/b.mp3"), ("set/none.mp3".into(), None)]);
        assert_eq!(songs(&linked, &["set/none.mp3"], &SongFolders::default()), [("set/none.mp3".into(), None)], "unlinked: only what it uses, not found");
    }

    /// Asking returns at once while the disk hangs; of what was asked meanwhile only the newest is looked for.
    #[test]
    fn a_slow_disk_holds_up_nobody() {
        let (go, waits) = channel();
        let songs = Arc::new(Songs::default());
        let finder = SongFinder::start(Arc::new(SlowDisk { go: Mutex::new(waits) }), songs.clone(), LOOK_AGAIN);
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

    /// A disk that has the files only from the second look on.
    struct LateDisk(AtomicUsize);

    impl TimelineStore for LateDisk {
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
            (self.0.fetch_add(1, Ordering::Relaxed) > 0).then(|| folder.join(below))
        }
    }

    /// A file not found is looked for again: a disk mounted after the start is noticed.
    #[test]
    fn a_file_not_found_is_looked_for_again() {
        let songs = Arc::new(Songs::default());
        let finder = SongFinder::start(Arc::new(LateDisk(AtomicUsize::new(0))), songs.clone(), Duration::from_millis(20));
        finder.find(search(&["a.mp3"]));
        let end = Instant::now() + Duration::from_secs(10);
        while songs.view().first().is_none_or(|song| song.state != SongFileState::Waiting) {
            assert!(Instant::now() < end, "not found again: {:?}", songs.view().first().map(|song| song.state.clone()));
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
