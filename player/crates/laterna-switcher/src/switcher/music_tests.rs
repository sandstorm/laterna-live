//! The music player on a show clock set by hand, its songs read already.

use std::collections::BTreeMap;

use parking_lot::Mutex;

use laterna_show_types::time::ShowSeconds;

use super::*;
use crate::playing::music::MusicFile;

const A: MusicSongId = MusicSongId(1);
const B: MusicSongId = MusicSongId(2);
const C: MusicSongId = MusicSongId(3);

/// The files that were looked for (None: it cannot be played).
#[derive(Default)]
struct TestFiles(Mutex<BTreeMap<String, Option<MusicFile>>>);

impl TestFiles {
    /// `files` are looked for; what is known of one stays.
    fn find(&self, files: Vec<String>) {
        let mut known = self.0.lock();
        *known = files.into_iter().map(|file| (file.clone(), known.get(&file).copied().unwrap_or(Some(MusicFile { seconds: None, is_read: false })))).collect();
    }

    /// `file` is read: 100 s.
    fn read(&self, file: &str) {
        self.0.lock().insert(file.into(), Some(MusicFile { seconds: Some(100.0), is_read: true }));
    }
}

impl MusicFiles for TestFiles {
    fn file(&self, file: &str) -> Option<MusicFile> {
        self.0.lock().get(file).copied().flatten()
    }
}

struct Stage {
    player: Music,
    files: Arc<TestFiles>,
}

impl Stage {
    /// Three songs of 100 s in a linked folder.
    fn new() -> Stage {
        let files = Arc::new(TestFiles::default());
        let mut stage = Stage { player: Music::new(Playlist::default(), files.clone()), files };
        let songs = ["set/a.mp3", "set/b.mp3", "set/c.mp3"];
        stage.at(0.0, MusicCommand::AddSongs { files: songs.map(String::from).to_vec() });
        for file in songs {
            stage.files.read(file);
        }
        stage
    }

    /// Whether it started music.
    fn at(&mut self, now: f64, command: MusicCommand) -> bool {
        self.player.command(command, ShowSeconds(now)).unwrap();
        if self.player.take_new_songs() {
            self.files.find(self.player.files());
        }
        self.player.take_started()
    }

    /// The command loop's rounds until `now`.
    fn until(&mut self, from: f64, now: f64) {
        for round in 0..=((now - from) * 20.0) as usize {
            self.player.settle(ShowSeconds(from + round as f64 / 20.0));
        }
    }

    /// The current song, its position in tenths of a second, whether it plays; the next song.
    fn now(&self, now: f64) -> (u32, i64, bool, u32) {
        let view = self.player.view(ShowSeconds(now));
        let plays = matches!(view.transport, MusicTransport::Playing { .. } | MusicTransport::FadingOut { .. });
        let current = self.player.playlist().current().unwrap().id.0;
        (current, (view.position * 10.0).round() as i64, plays, view.next.map_or(0, |id| id.0))
    }
}

#[test]
fn plays_pauses_and_seeks() {
    let mut stage = Stage::new();
    assert_eq!(stage.now(0.0), (1, 0, false, 2));
    assert!(stage.at(0.0, MusicCommand::PlayMusic));
    assert_eq!(stage.now(10.1), (1, 100, true, 2), "a tenth of a second for the sound device");
    stage.at(20.1, MusicCommand::PauseMusic);
    assert_eq!(stage.now(50.0), (1, 200, false, 2));
    stage.at(50.0, MusicCommand::SeekMusic { at: 60.0 });
    assert_eq!(stage.now(50.0), (1, 600, false, 2));
    stage.at(50.0, MusicCommand::PlayMusic);
    stage.at(55.0, MusicCommand::SeekMusic { at: 5.0 });
    assert_eq!(stage.now(56.0), (1, 60, true, 2));
    assert!(stage.player.command(MusicCommand::SeekMusic { at: f64::NAN }, ShowSeconds(56.0)).is_err());
}

/// Song after song without a gap or a fade, after the last one the first.
#[test]
fn keeps_going() {
    let mut stage = Stage::new();
    stage.at(-0.1, MusicCommand::PlayMusic);
    stage.until(0.0, 99.5);
    let runs = stage.player.playing().runs.clone();
    assert_eq!(runs.iter().map(|run| (run.song, run.begins(), run.fades_in)).collect::<Vec<_>>(), [(A, ShowSeconds(0.0), false), (B, ShowSeconds(100.0), false)], "known before it begins");
    stage.until(99.5, 110.0);
    assert_eq!(stage.now(110.0), (2, 100, true, 3));
    stage.until(110.0, 310.0);
    assert_eq!(stage.now(310.0), (1, 100, true, 2), "round and round");
}

#[test]
fn stops_after_the_song() {
    let mut stage = Stage::new();
    stage.at(-0.1, MusicCommand::PlayMusic);
    stage.until(0.0, 99.5);
    stage.at(99.5, MusicCommand::SetAfterSong { after: AfterSong::Stop });
    assert_eq!(stage.player.playing().runs.len(), 1, "the one that would have followed does not");
    stage.until(99.5, 101.0);
    assert_eq!(stage.now(101.0), (2, 0, false, 3), "ready at the next one");
}

/// A linked folder becomes the playlist while one of its songs plays: that one goes on.
#[test]
fn a_folder_is_the_playlist() {
    let mut stage = Stage::new();
    stage.at(0.0, MusicCommand::PlayMusic);
    let files = |names: [&str; 2]| names.map(|name| format!("set/{name}.mp3")).to_vec();
    stage.at(1.0, MusicCommand::PlayFolder { folder: "set".into(), files: files(["a", "d"]) });
    let playlist = stage.player.playlist();
    let songs: Vec<&str> = playlist.songs().iter().map(|song| song.file.as_str()).collect();
    assert_eq!((songs, playlist.folder()), (vec!["set/a.mp3", "set/d.mp3"], Some("set")));
    assert_eq!(stage.player.playing().runs.len(), 1, "it plays on");
    for wrong in [MusicCommand::PlayFolder { folder: "set".into(), files: vec!["other/a.mp3".into()] }, MusicCommand::PlayFolder { folder: "set".into(), files: vec![] }] {
        assert!(stage.player.command(wrong, ShowSeconds(1.0)).is_err());
    }
}

/// While music plays a tap only says what comes next; "next" crosses over to it.
#[test]
fn a_chosen_song_comes_next() {
    let mut stage = Stage::new();
    stage.at(-0.1, MusicCommand::PlayMusic);
    assert!(!stage.at(10.0, MusicCommand::ChooseSong { song: C }));
    assert_eq!(stage.now(10.0), (1, 100, true, 3));
    stage.at(20.0, MusicCommand::NextSong);
    assert_eq!(stage.now(21.1), (3, 10, true, 1));
    let runs = stage.player.playing().runs.clone();
    let level = |song, now| runs.iter().find(|run| run.song == song).unwrap().level(now);
    assert_eq!((level(A, ShowSeconds(20.1)), level(C, ShowSeconds(20.1)), level(A, ShowSeconds(22.1)), level(C, ShowSeconds(22.1))), (1.0, 0.0, 0.0, 1.0));
    let both = level(A, ShowSeconds(21.1)).powi(2) + level(C, ShowSeconds(21.1)).powi(2);
    assert!((both - 1.0).abs() < 1e-5, "as loud together as one alone: {both}");
    stage.until(20.0, 30.0);
    assert_eq!(stage.player.playing().runs.len(), 1);
}

/// Standing, a tap on a song starts it, as soon as it is read.
#[test]
fn waits_for_a_song_that_is_not_read() {
    let mut stage = Stage::new();
    stage.at(0.0, MusicCommand::AddSongs { files: vec!["set/d.mp3".into()] });
    let d = MusicSongId(4);
    assert!(stage.at(0.0, MusicCommand::ChooseSong { song: d }));
    assert_eq!(stage.player.view(ShowSeconds(0.0)).transport, MusicTransport::Starting);
    assert_eq!(stage.player.playing().soon[0], "set/d.mp3", "read first");
    stage.files.read("set/d.mp3");
    stage.until(5.0, 6.0);
    assert_eq!(stage.now(6.1), (4, 10, true, 1), "from its beginning");
}

#[test]
fn a_song_that_cannot_be_read_is_left_out() {
    let mut stage = Stage::new();
    stage.files.0.lock().insert("set/b.mp3".into(), None);
    assert_eq!(stage.now(0.0).3, 3);
    stage.at(0.0, MusicCommand::ChooseSong { song: B });
    assert_eq!(stage.player.view(ShowSeconds(0.0)).transport, MusicTransport::Stopped);
}

#[test]
fn fades_out() {
    let mut stage = Stage::new();
    stage.at(-0.1, MusicCommand::PlayMusic);
    stage.at(10.0, MusicCommand::FadeOutMusic);
    stage.until(10.0, 12.0);
    assert!(matches!(stage.player.view(ShowSeconds(12.0)).transport, MusicTransport::FadingOut { .. }));
    stage.until(12.0, 20.0);
    assert_eq!(stage.now(20.0), (1, 140, false, 2), "stands where it was silent");
    stage.at(20.0, MusicCommand::PlayMusic);
    stage.at(21.0, MusicCommand::FadeOutMusic);
    stage.at(22.0, MusicCommand::PlayMusic);
    stage.until(22.0, 30.0);
    assert!(stage.now(30.0).2, "Play while it fades: it plays");
}

#[test]
fn a_timeline_on_air_keeps_it_silent() {
    let mut stage = Stage::new();
    let timeline = SceneId::from("g/evening");
    stage.player.set_held_by(Some(timeline));
    for command in [MusicCommand::PlayMusic, MusicCommand::NextSong, MusicCommand::ChooseSong { song: B }] {
        assert!(stage.player.command(command, ShowSeconds(0.0)).unwrap_err().contains("g/evening"));
        assert!(!stage.player.take_started());
    }
    assert_eq!(stage.now(0.0), (2, 0, false, 3), "the tapped song is ready");
}

#[test]
fn the_song_that_plays_stays_in_the_playlist() {
    let mut stage = Stage::new();
    stage.at(0.0, MusicCommand::PlayMusic);
    assert!(stage.player.command(MusicCommand::DropSong { song: A }, ShowSeconds(1.0)).is_err());
    stage.at(1.0, MusicCommand::DropSong { song: B });
    assert_eq!(stage.now(1.1), (1, 10, true, 3));
    assert!(stage.player.command(MusicCommand::AddSongs { files: vec!["../a.mp3".into()] }, ShowSeconds(1.0)).is_err());
}

/// After a restart it stands where it was.
#[test]
fn stands_where_it_was_left() {
    let mut stage = Stage::new();
    stage.at(-0.1, MusicCommand::NextSong);
    stage.player.keep_position(ShowSeconds(30.0));
    let again = Music::new(stage.player.playlist().clone(), stage.files.clone());
    let view = again.view(ShowSeconds(0.0));
    assert_eq!((view.transport, view.position), (MusicTransport::Stopped, 30.0));
    assert_eq!(again.playlist().current().unwrap().id, B);
}
