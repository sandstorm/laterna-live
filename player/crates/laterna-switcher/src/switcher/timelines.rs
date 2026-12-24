//! `Timelines`: the show's timelines while it runs: what is in them, where they are, and whether they can be changed. The
//! switcher holds the one valid version of each; control surfaces send their edits and see everybody's in the snapshot.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::api::command::TimelineCommand;
use laterna_core::show::ids::SceneId;
use laterna_core::api::timeline_view::TimelineView;
use laterna_core::ports::TimelineStore;
use laterna_core::show::state::linked_file;
use laterna_core::show::timeline::{Timeline, TimelineEdit};

use crate::playing::timelines::{LiveTimeline, LiveTimelines, Transport};
use super::song_finder::TimelineSearch;

pub(super) struct Timelines {
    store: Arc<dyn TimelineStore>,
    timelines: BTreeMap<SceneId, Running>,
    /// what the sources that show them read
    live: Arc<LiveTimelines>,
    /// one of them uses a sound file it did not use before
    new_songs: bool,
}

/// The same refusal again within this many seconds of the last one is not logged: a drag sends an edit per frame.
const SAME_REFUSAL: f64 = 10.0;

/// Seconds from Play to a song's first sample: the sound that waits in the device's queue is over then.
pub(super) const SOUND_LEAD: f64 = 0.1;

/// The lists of edits a timeline did not take.
#[derive(Default)]
struct Refusals {
    count: u64,
    /// why the last one was, and when
    last: Option<(String, ShowSeconds)>,
}

impl Refusals {
    /// One more, at `now`; whether it is worth a line in the log.
    fn add(&mut self, reason: &str, now: ShowSeconds) -> bool {
        self.count += 1;
        let logged = self.last.as_ref().is_some_and(|(last, at)| last == reason && now - *at < SAME_REFUSAL);
        self.last = Some((reason.to_string(), now));
        !logged
    }
}

/// A timeline of the show.
struct Running {
    file: PathBuf,
    timeline: Arc<Timeline>,
    /// the files of linked folders that it uses, used since the show started, or that were chosen for it (an undone song is
    /// not read again)
    linked: BTreeSet<String>,
    revision: u64,
    refusals: Refusals,
    transport: Transport,
    on_air: bool,
    /// unlocked while on air; forgotten when it leaves
    unlocked: bool,
    error: Option<String>,
}

impl Running {
    /// As its file has it; it stands at `position`.
    fn read(file: PathBuf, position: f64, store: &dyn TimelineStore) -> Running {
        let (timeline, error) = match store.load(&file) {
            Ok(timeline) => (timeline, None),
            Err(error) => (Timeline::default(), Some(error)),
        };
        Running { file, linked: linked_songs(&timeline), timeline: Arc::new(timeline), revision: 0, refusals: Refusals::default(), transport: Transport::Stopped(position), on_air: false, unlocked: false, error }
    }

    /// The seconds Play waits at `position`: with a song there, until the sound device can play its first beat too.
    fn lead_in(&self, position: f64) -> f64 {
        let song = self.timeline.songs.iter().any(|song| song.start < position + SOUND_LEAD && position < song.end());
        if song { SOUND_LEAD } else { 0.0 }
    }

    /// Where its sound files are looked for: beside it, and the linked ones that it has or that can still be found.
    fn song_search(&self, scene: &SceneId) -> TimelineSearch {
        TimelineSearch { scene: scene.clone(), file: self.file.clone(), linked: self.linked.clone(), used: linked_songs(&self.timeline) }
    }

    fn has_songs(&self) -> bool {
        !self.timeline.songs.is_empty()
    }

    fn plays_songs(&self) -> bool {
        self.has_songs() && self.transport.playing() && !self.transport.fading_out()
    }

    fn locked(&self) -> bool {
        self.on_air && !self.unlocked
    }
}

/// The files of linked folders that its songs name.
fn linked_songs(timeline: &Timeline) -> BTreeSet<String> {
    timeline.songs.iter().filter(|song| linked_file(&song.file).is_some()).map(|song| song.file.clone()).collect()
}

impl Timelines {
    pub(super) fn new(store: Arc<dyn TimelineStore>, live: Arc<LiveTimelines>) -> Timelines {
        Timelines { store, timelines: BTreeMap::new(), live, new_songs: false }
    }

    /// The show's timelines are these scenes, with their files: new ones are read and stand where they were left
    /// (`positions`), the others stay as they are here (their files are written by this program only); one whose file could
    /// not be read is read again (somebody may have repaired it).
    pub(super) fn set_scenes(&mut self, scenes: impl Iterator<Item = (SceneId, PathBuf)>, positions: &BTreeMap<SceneId, f64>) {
        let mut before = std::mem::take(&mut self.timelines);
        for (scene, file) in scenes {
            let left_at = positions.get(&scene).copied().unwrap_or(0.0);
            let running = match before.remove(&scene) {
                Some(broken) if broken.error.is_some() => {
                    // (another revision: the pages fetch what is in it)
                    let read = Running::read(file, broken.transport.position(ShowSeconds::default()), &*self.store);
                    Running { revision: broken.revision + 1, ..read }
                }
                Some(running) => running,
                None => Running::read(file, left_at, &*self.store),
            };
            if let Some(error) = running.error.as_ref().filter(|_| running.revision == 0) {
                log::warn!("timeline {}: {}", scene.as_str(), error);
            }
            self.timelines.insert(scene, running);
        }
        self.show();
    }

    /// An empty timeline in the folder `name` of the group's folder; the next scan finds it.
    pub(super) fn create(&self, group: &Path, name: &str) -> Result<(), String> {
        let name = name.trim();
        let unusable = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
        if name.is_empty() || name.len() > 100 || name.starts_with('.') || name.contains(unusable) {
            return Err(format!("{:?} cannot be the name of a folder", name));
        }
        self.store.create(&group.join(name).join("timeline.json"))
    }

    /// The sound files each of them can use, with those of the linked `folders`.
    pub(super) fn song_search(&self) -> Vec<TimelineSearch> {
        self.timelines.iter().map(|(scene, running)| running.song_search(scene)).collect()
    }

    pub(super) fn has(&self, scene: &SceneId) -> bool {
        self.timelines.contains_key(scene)
    }

    /// Whether one uses a sound file since the last call that it did not use before.
    pub(super) fn take_new_songs(&mut self) -> bool {
        std::mem::take(&mut self.new_songs)
    }

    /// The sources show them as they are now, from their next frame on.
    fn show(&self) {
        let live = |running: &Running| LiveTimeline { timeline: running.timeline.clone(), transport: running.transport };
        self.live.set(self.timelines.iter().map(|(scene, running)| (scene.clone(), live(running))).collect());
    }

    /// Which ones are on air now, as `on_air` says: one that comes on air is locked.
    pub(super) fn set_on_air(&mut self, on_air: impl Fn(&SceneId) -> bool) {
        for (scene, running) in &mut self.timelines {
            running.on_air = on_air(scene);
            running.unlocked &= running.on_air;
        }
    }

    /// Carries out `command` on the timeline `scene`; `now`: the show clock's seconds. An error, which is in the log: why
    /// it did not.
    pub(super) fn command(&mut self, scene: &SceneId, command: TimelineCommand, now: ShowSeconds) -> Result<(), String> {
        let done = match command {
            TimelineCommand::Edit { edits } => self.edit(scene, edits).map_err(|reason| (self.refused(scene, &reason, now), reason)),
            command => self.play(scene, command, now).map_err(|reason| (true, reason)),
        };
        done.map_err(|(to_log, reason)| {
            if to_log {
                log::warn!("timeline {}: {}", scene.as_str(), reason);
            }
            reason
        })
    }

    /// Counts a refused list of edits; whether to log it.
    fn refused(&mut self, scene: &SceneId, reason: &str, now: ShowSeconds) -> bool {
        self.timelines.get_mut(scene).is_none_or(|running| running.refusals.add(reason, now))
    }

    /// Every command but the edits: where it is, and its lock.
    fn play(&mut self, scene: &SceneId, command: TimelineCommand, now: ShowSeconds) -> Result<(), String> {
        let running = self.timelines.get_mut(scene).ok_or("there is no such timeline")?;
        let position = running.transport.position(now);
        match command {
            TimelineCommand::Play if running.transport.playing() && !running.transport.fading_out() => {}
            TimelineCommand::Play => {
                running.transport = Transport::play(position, now, running.lead_in(position));
                if running.has_songs() {
                    self.fade_out_but(Some(scene), now);
                }
            }
            // (nothing to fade)
            TimelineCommand::FadeOut if !running.has_songs() => running.transport = Transport::Stopped(position),
            TimelineCommand::FadeOut => running.transport = running.transport.fade_out(now),
            TimelineCommand::Stop => running.transport = Transport::Stopped(position),
            TimelineCommand::Seek { at } if at.is_finite() => running.transport = running.transport.moved(at.max(0.0), now),
            TimelineCommand::Seek { .. } => return Err("no such position".into()),
            TimelineCommand::Lock { locked } => running.unlocked = running.on_air && !locked,
            TimelineCommand::AddSongFile { file } if linked_file(&file).is_some() => {
                running.linked.insert(file);
                // (also one it has: its folder may be back)
                self.new_songs = true;
            }
            TimelineCommand::AddSongFile { file } => return Err(format!("{:?} is no file of a linked folder", file)),
            // (edits: above; a scrub the desk gives to the sound)
            TimelineCommand::Edit { .. } | TimelineCommand::Scrub { .. } => {}
        }
        self.show();
        Ok(())
    }

    /// Two songs at once are never meant: the timelines with songs fade out, but for `scene`.
    fn fade_out_but(&mut self, scene: Option<&SceneId>, now: ShowSeconds) {
        for (_, other) in self.timelines.iter_mut().filter(|(other, running)| Some(*other) != scene && running.has_songs()) {
            other.transport = other.transport.fade_out(now);
        }
    }

    /// The timelines with songs fade out: the music player plays.
    pub(super) fn fade_out_songs(&mut self, now: ShowSeconds) {
        self.fade_out_but(None, now);
        self.show();
    }

    /// Whether one plays its songs.
    pub(super) fn play_songs(&self) -> bool {
        self.timelines.values().any(Running::plays_songs)
    }

    /// The one on air that plays its songs.
    pub(super) fn songs_on_air(&self) -> Option<&SceneId> {
        self.timelines.iter().find(|(_, running)| running.on_air && running.plays_songs()).map(|(scene, _)| scene)
    }

    /// Those that faded out before `now` stand.
    pub(super) fn settle(&mut self, now: ShowSeconds) {
        let mut changed = false;
        for running in self.timelines.values_mut() {
            let settled = running.transport.settled(now);
            changed |= settled != running.transport;
            running.transport = settled;
        }
        if changed {
            self.show();
        }
    }

    /// All of `edits` or, with an error, none.
    fn edit(&mut self, scene: &SceneId, edits: Vec<TimelineEdit>) -> Result<(), String> {
        let shows_a_timeline = |edit: &TimelineEdit| matches!(edit, TimelineEdit::PutClip { clip, .. } if self.timelines.contains_key(&clip.scene));
        if edits.iter().any(shows_a_timeline) {
            return Err("a timeline cannot be a clip".into());
        }
        let running = self.timelines.get_mut(scene).ok_or("there is no such timeline")?;
        if let Some(error) = &running.error {
            return Err(format!("its file cannot be read ({})", error));
        }
        if running.locked() {
            return Err("it is on air and locked".into());
        }
        let edited = (*running.timeline).clone().edited(edits)?;
        if edited != *running.timeline {
            running.timeline = Arc::new(edited);
            running.revision += 1;
            let linked = running.linked.len();
            running.linked.append(&mut linked_songs(&running.timeline));
            self.new_songs |= running.linked.len() > linked;
            self.store.save(&running.file, &running.timeline);
            self.show();
        }
        Ok(())
    }

    /// Everything about them when the show clock is at `now`.
    pub(super) fn views(&self, now: ShowSeconds) -> Vec<TimelineView> {
        let view = |(scene, running): (&SceneId, &Running)| TimelineView {
            scene: scene.clone(),
            timeline: running.timeline.clone(),
            revision: running.revision,
            refused: running.refusals.count,
            playing: running.transport.playing(),
            fading_out: running.transport.fading_out(),
            position: running.transport.position(now),
            on_air: running.on_air,
            locked: running.locked(),
            error: running.error.clone(),
        };
        self.timelines.iter().map(view).collect()
    }

    /// Where each of them is when the show clock is at `now`, in seconds.
    pub(super) fn positions(&self, now: ShowSeconds) -> BTreeMap<SceneId, f64> {
        self.timelines.iter().map(|(scene, running)| (scene.clone(), running.transport.position(now))).collect()
    }

    /// Returns once every edit is kept (quitting).
    pub(super) fn flush(&self) {
        self.store.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_core::testing::MemoryTimelines;
    use serde_json::json;
    use super::super::song_finder::SongSearch;
    use laterna_core::api::song_view::SongOwner;
    use laterna_core::show::state::SongFolders;

    fn edit(scene: &str) -> TimelineCommand {
        serde_json::from_value(json!({"do": "edit", "edits": [{"do": "putClip", "target": {"me": "A"}, "clip": {"id": 1, "start": 0, "length": 8, "scene": scene}}]})).unwrap()
    }

    /// The timelines "g/show" and "g/other", empty.
    fn timelines() -> (Timelines, Arc<MemoryTimelines>, SceneId) {
        let store = Arc::new(MemoryTimelines::default());
        let mut timelines = Timelines::new(store.clone(), Default::default());
        timelines.set_scenes(["g/show", "g/other"].map(|id| (SceneId::from(id), PathBuf::from(id))).into_iter(), &BTreeMap::new());
        (timelines, store, "g/show".into())
    }

    fn view(timelines: &Timelines, now: ShowSeconds) -> TimelineView {
        timelines.views(now).into_iter().find(|view| view.scene.as_str() == "g/show").unwrap()
    }

    #[test]
    fn a_new_one() {
        let (t, store, _) = timelines();
        t.create(Path::new("/show/g"), " evening 1 ").unwrap();
        assert!(store.saved("/show/g/evening 1/timeline.json").is_some());
        assert!(t.create(Path::new("/show/g"), "evening 1").is_err(), "there already");
        for name in ["", " ", "..", ".x", "../x", "a/b", "a\\b", "a\nb"] {
            assert!(t.create(Path::new("/show/g"), name).is_err(), "{:?}", name);
        }
    }

    #[test]
    fn plays_with_the_show_clock() {
        let (mut t, _, id) = timelines();
        let at = |t: &Timelines, now| (view(t, now).playing, view(t, now).position);
        assert_eq!(at(&t, ShowSeconds(100.0)), (false, 0.0), "stands until Play");
        t.command(&id, TimelineCommand::Play, ShowSeconds(100.0)).unwrap();
        assert_eq!(at(&t, ShowSeconds(107.5)), (true, 7.5));
        t.command(&id, TimelineCommand::Play, ShowSeconds(107.5)).unwrap();
        assert_eq!(at(&t, ShowSeconds(108.0)), (true, 8.0), "Play again changes nothing");
        t.command(&id, TimelineCommand::Seek { at: 60.0 }, ShowSeconds(110.0)).unwrap();
        assert_eq!(at(&t, ShowSeconds(111.0)), (true, 61.0), "goes on from there");
        t.command(&id, TimelineCommand::Stop, ShowSeconds(112.0)).unwrap();
        t.command(&id, TimelineCommand::Seek { at: -3.0 }, ShowSeconds(112.0)).unwrap();
        assert_eq!(at(&t, ShowSeconds(500.0)), (false, 0.0));
        assert!(t.command(&id, TimelineCommand::Seek { at: f64::NAN }, ShowSeconds(0.0)).is_err());
        assert!(t.command(&"g/none".into(), TimelineCommand::Play, ShowSeconds(0.0)).is_err());
    }

    #[test]
    fn it_stands_where_it_was_left() {
        let (mut t, store, id) = timelines();
        t.command(&id, TimelineCommand::Seek { at: 30.0 }, ShowSeconds(0.0)).unwrap();
        t.command(&id, TimelineCommand::Play, ShowSeconds(10.0)).unwrap();
        let left = t.positions(ShowSeconds(14.0));
        assert_eq!(left[&id], 34.0);
        let scenes = || [(id.clone(), PathBuf::from("g/show"))].into_iter();
        let mut again = Timelines::new(store, Default::default());
        again.set_scenes(scenes(), &left);
        assert_eq!((view(&again, ShowSeconds(3.0)).playing, view(&again, ShowSeconds(3.0)).position), (false, 34.0), "waits for Play");
        again.command(&id, TimelineCommand::Seek { at: 5.0 }, ShowSeconds(4.0)).unwrap();
        again.set_scenes(scenes(), &left);
        assert_eq!(view(&again, ShowSeconds(4.0)).position, 5.0, "a rescan does not move it");
    }

    /// One with a song from its start on.
    fn with_song(timelines: &mut Timelines, scene: &str) -> SceneId {
        let id = SceneId::from(scene);
        let song = json!({"do": "edit", "edits": [{"do": "putSong", "song": {"id": 1, "file": "a.wav", "start": 0.0, "length": 600.0, "grid": {"bpm": 120.0, "first": 0.0}}}]});
        timelines.command(&id, serde_json::from_value(song).unwrap(), ShowSeconds(0.0)).unwrap();
        id
    }

    #[test]
    fn fades_out_then_stands() {
        let (mut t, _, silent) = timelines();
        let id = with_song(&mut t, "g/other");
        let now = |t: &Timelines, id: &SceneId, now| {
            let view = t.views(now).into_iter().find(|view| view.scene == *id).unwrap();
            (view.playing, view.fading_out, (view.position * 1000.0).round() / 1000.0)
        };
        t.command(&id, TimelineCommand::Play, ShowSeconds(0.0)).unwrap();
        t.command(&id, TimelineCommand::FadeOut, ShowSeconds(10.1)).unwrap();
        t.command(&id, TimelineCommand::FadeOut, ShowSeconds(12.1)).unwrap();
        t.settle(ShowSeconds(13.0));
        assert_eq!(now(&t, &id, ShowSeconds(13.0)), (true, true, 12.9), "plays on; asked again, it takes no longer");
        t.settle(ShowSeconds(20.0));
        assert_eq!(now(&t, &id, ShowSeconds(20.0)), (false, false, 14.0), "stands where it was silent");
        t.command(&id, TimelineCommand::Play, ShowSeconds(20.0)).unwrap();
        t.command(&id, TimelineCommand::FadeOut, ShowSeconds(22.0)).unwrap();
        t.command(&id, TimelineCommand::Play, ShowSeconds(23.0)).unwrap();
        t.settle(ShowSeconds(40.0));
        assert!(now(&t, &id, ShowSeconds(40.0)).0 && !now(&t, &id, ShowSeconds(40.0)).1, "Play while it fades: it plays");
        t.command(&silent, TimelineCommand::Play, ShowSeconds(40.0)).unwrap();
        assert!(!now(&t, &id, ShowSeconds(40.0)).1, "one without songs disturbs nobody");
        t.command(&silent, TimelineCommand::FadeOut, ShowSeconds(41.0)).unwrap();
        assert_eq!(now(&t, &silent, ShowSeconds(41.0)), (false, false, 1.0), "no songs: stands at once");
    }

    #[test]
    fn one_timeline_is_heard() {
        let (mut t, _, _) = timelines();
        let (first, second) = (with_song(&mut t, "g/show"), with_song(&mut t, "g/other"));
        t.command(&first, TimelineCommand::Play, ShowSeconds(0.0)).unwrap();
        t.command(&second, TimelineCommand::Play, ShowSeconds(5.0)).unwrap();
        let fading = |t: &Timelines| t.views(ShowSeconds(5.0)).iter().map(|view| (view.scene.clone(), view.playing, view.fading_out)).collect::<Vec<_>>();
        assert_eq!(fading(&t), [(second.clone(), true, false), (first.clone(), true, true)]);
        t.settle(ShowSeconds(9.5));
        assert_eq!(fading(&t), [(second.clone(), true, false), (first.clone(), false, false)]);
        // the music player
        assert!(t.play_songs() && t.songs_on_air().is_none());
        t.set_on_air(|scene| *scene == second);
        assert_eq!(t.songs_on_air(), Some(&second));
        t.fade_out_songs(ShowSeconds(10.0));
        assert_eq!(fading(&t), [(second, true, true), (first, false, false)]);
        assert!(!t.play_songs() && t.songs_on_air().is_none());
    }

    #[test]
    fn files_of_linked_folders() {
        let (mut t, store, id) = timelines();
        let song = |id: u32, file: &str| json!({"do": "putSong", "song": {"id": id, "file": file, "start": 100 * id, "length": 60.0, "grid": {"bpm": 120.0, "first": 0.0}}});
        let edit = |edit: serde_json::Value| serde_json::from_value::<TimelineCommand>(json!({"do": "edit", "edits": [edit]})).unwrap();
        let folders = SongFolders::default().with("/music/set".into()).unwrap();
        let songs = |t: &Timelines, folders: &SongFolders| {
            let search = SongSearch { show: "/show".into(), folders: folders.clone(), timelines: t.song_search(), music: vec![] };
            let (_, songs) = search.places(&*store).into_iter().find(|(owner, _)| *owner == SongOwner::Timeline("g/show".into())).unwrap();
            songs.into_iter().map(|song| (song.name, song.path)).collect::<Vec<_>>()
        };
        let found = |name: &str| (name.to_string(), Some(PathBuf::from("/music").join(name)));
        t.command(&id, TimelineCommand::AddSongFile { file: "set/a.mp3".into() }, ShowSeconds(0.0)).unwrap();
        assert!(t.take_new_songs() && !t.take_new_songs());
        assert!(t.command(&id, TimelineCommand::AddSongFile { file: "set/../../b.mp3".into() }, ShowSeconds(0.0)).is_err());
        assert_eq!(songs(&t, &folders), [found("set/a.mp3")]);
        t.command(&id, edit(song(1, "set/late/b.mp3")), ShowSeconds(0.0)).unwrap();
        assert!(t.take_new_songs());
        t.command(&id, edit(song(2, "set/none.mp3")), ShowSeconds(0.0)).unwrap();
        t.command(&id, edit(json!({"do": "removeSong", "id": 1})), ShowSeconds(0.0)).unwrap();
        assert_eq!(songs(&t, &folders), [found("set/a.mp3"), found("set/late/b.mp3"), ("set/none.mp3".into(), None)], "a removed one can come back");
        assert_eq!(songs(&t, &SongFolders::default()), [("set/none.mp3".into(), None)], "unlinked: only what it uses, not found");
        // started again: what its songs name
        store.flush();
        let mut again = Timelines::new(store.clone(), Default::default());
        again.set_scenes([(id.clone(), PathBuf::from("g/show"))].into_iter(), &BTreeMap::new());
        assert_eq!(songs(&again, &folders), [("set/none.mp3".into(), None)]);
    }

    #[test]
    fn play_waits_for_the_first_beat() {
        let (mut t, _, id) = timelines();
        let song = json!({"do": "edit", "edits": [{"do": "putSong", "song": {"id": 1, "file": "a.wav", "start": 4.0, "length": 60.0, "grid": {"bpm": 120.0, "first": 0.0}}}]});
        t.command(&id, serde_json::from_value(song).unwrap(), ShowSeconds(0.0)).unwrap();
        t.command(&id, TimelineCommand::Seek { at: 4.0 }, ShowSeconds(0.0)).unwrap();
        t.command(&id, TimelineCommand::Play, ShowSeconds(50.0)).unwrap();
        let at = [50.05, 50.1, 51.1].map(|now| (view(&t, ShowSeconds(now)).position * 1000.0).round());
        assert_eq!(at, [4000.0, 4000.0, 5000.0], "a tenth of a second for the sound device");
    }

    #[test]
    fn leaving_the_air_does_not_stop_it() {
        let (mut t, _, id) = timelines();
        t.command(&id, TimelineCommand::Play, ShowSeconds(0.0)).unwrap();
        t.set_on_air(|_| true);
        t.set_on_air(|_| false);
        assert_eq!((view(&t, ShowSeconds(9.0)).playing, view(&t, ShowSeconds(9.0)).position), (true, 9.0));
    }

    #[test]
    fn on_air_it_is_locked() {
        let (mut t, store, id) = timelines();
        t.command(&id, edit("g/a"), ShowSeconds(0.0)).unwrap();
        assert_eq!((view(&t, ShowSeconds(0.0)).revision, store.saved("g/show").as_ref()), (1, Some(&*view(&t, ShowSeconds(0.0)).timeline)));
        t.command(&id, edit("g/a"), ShowSeconds(0.0)).unwrap();
        assert_eq!(view(&t, ShowSeconds(0.0)).revision, 1, "the same again is no change");
        t.command(&id, TimelineCommand::Lock { locked: false }, ShowSeconds(0.0)).unwrap();
        t.set_on_air(|_| true);
        assert!(view(&t, ShowSeconds(0.0)).locked, "unlocking it before does not count");
        assert!(t.command(&id, edit("g/b"), ShowSeconds(0.0)).unwrap_err().contains("locked"));
        t.command(&id, TimelineCommand::Play, ShowSeconds(0.0)).unwrap();
        t.command(&id, TimelineCommand::Lock { locked: false }, ShowSeconds(0.0)).unwrap();
        t.set_on_air(|_| true);
        t.command(&id, edit("g/b"), ShowSeconds(0.0)).unwrap();
        assert_eq!((view(&t, ShowSeconds(0.0)).revision, view(&t, ShowSeconds(0.0)).locked), (2, false), "unlocked: edits go on air");
        t.set_on_air(|_| false);
        t.set_on_air(|_| true);
        assert!(view(&t, ShowSeconds(0.0)).locked, "the next time it is locked again");
    }

    #[test]
    fn a_refused_list_changes_nothing() {
        let (mut t, store, id) = timelines();
        let clip = |id: u32, start: f64| json!({"do": "putClip", "target": {"me": "A"}, "clip": {"id": id, "start": start, "length": 8, "scene": "g/a"}});
        let edit = |edits: serde_json::Value| serde_json::from_value::<TimelineCommand>(json!({"do": "edit", "edits": edits})).unwrap();
        t.command(&id, edit(json!([clip(1, 0.0)])), ShowSeconds(0.0)).unwrap();
        let before = view(&t, ShowSeconds(0.0));
        assert!(t.command(&id, edit(json!([clip(3, 20.0), clip(2, 4.0)])), ShowSeconds(0.0)).unwrap_err().contains("overlap"));
        assert_eq!(view(&t, ShowSeconds(0.0)), TimelineView { refused: 1, ..before.clone() }, "clip 3 would fit, but the list is one");
        assert_eq!(store.saved("g/show").as_ref(), Some(&*before.timeline));
        t.set_on_air(|_| true);
        t.command(&id, edit(json!([clip(2, 8.0)])), ShowSeconds(0.0)).unwrap_err();
        assert_eq!((view(&t, ShowSeconds(0.0)).revision, view(&t, ShowSeconds(0.0)).refused), (1, 2), "locked: refused too");
        t.command(&id, TimelineCommand::Seek { at: f64::NAN }, ShowSeconds(0.0)).unwrap_err();
        assert_eq!(view(&t, ShowSeconds(0.0)).refused, 2, "no edit");
    }

    #[test]
    fn a_refusal_is_logged_once_per_drag() {
        let mut refusals = Refusals::default();
        assert_eq!([0.0, 0.1, 9.0, 18.0].map(|now| refusals.add("overlap", ShowSeconds(now))), [true, false, false, false]);
        assert_eq!([refusals.add("locked", ShowSeconds(18.1)), refusals.add("locked", ShowSeconds(40.0))], [true, true], "another one; the same much later");
        assert_eq!(refusals.count, 6);
    }

    #[test]
    fn what_cannot_be_edited() {
        let (mut t, store, id) = timelines();
        assert!(t.command(&id, edit("g/other"), ShowSeconds(0.0)).unwrap_err().contains("cannot be a clip"));
        store.break_file("g/broken");
        t.command(&id, edit("g/a"), ShowSeconds(0.0)).unwrap();
        t.set_scenes(["g/show", "g/broken"].map(|id| (SceneId::from(id), PathBuf::from(id))).into_iter(), &BTreeMap::new());
        assert_eq!(view(&t, ShowSeconds(0.0)).revision, 1, "a rescan leaves it as it is");
        assert!(t.command(&"g/broken".into(), edit("g/a"), ShowSeconds(0.0)).unwrap_err().contains("cannot be read"));
        assert_eq!(store.saved("g/broken"), None, "its file stays");
        assert_eq!((view(&t, ShowSeconds(0.0)).refused, t.views(ShowSeconds(0.0)).iter().map(|view| view.refused).sum::<u64>()), (1, 2), "counted");
        assert!(t.command(&"g/other".into(), TimelineCommand::Play, ShowSeconds(0.0)).is_err(), "gone from the show");
        store.repair_file("g/broken");
        t.set_scenes(["g/show", "g/broken"].map(|id| (SceneId::from(id), PathBuf::from(id))).into_iter(), &BTreeMap::new());
        let repaired = t.views(ShowSeconds(0.0)).into_iter().find(|view| view.scene.as_str() == "g/broken").unwrap();
        assert_eq!((repaired.error, repaired.revision), (None, 1), "repaired, a rescan reads it again");
        t.command(&"g/broken".into(), edit("g/a"), ShowSeconds(0.0)).unwrap();
    }
}
