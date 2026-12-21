//! `Timelines`: the show's timelines while it runs: what is in them, where they are, and whether they can be changed. The
//! switcher holds the one valid version of each; control surfaces send their edits and see everybody's in the snapshot.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use laterna_core::api::command::{SceneId, TimelineCommand};
use laterna_core::api::timeline_view::TimelineView;
use laterna_core::ports::TimelineStore;
use laterna_core::show::timeline::{Timeline, TimelineEdit};

pub(super) struct Timelines {
    store: Arc<dyn TimelineStore>,
    timelines: BTreeMap<SceneId, Running>,
}

/// A timeline of the show.
struct Running {
    file: PathBuf,
    timeline: Arc<Timeline>,
    revision: u64,
    transport: Transport,
    on_air: bool,
    /// unlocked while on air; forgotten when it leaves
    unlocked: bool,
    error: Option<String>,
}

/// Where a timeline is. It goes on with the show clock, whether it is on air or not.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Transport {
    /// stands at these seconds
    Stopped(f64),
    /// plays: its start was at these seconds of the show clock
    Playing { start: f64 },
}

impl Transport {
    /// Its position when the show clock is at `now`.
    fn position(self, now: f64) -> f64 {
        match self {
            Transport::Stopped(position) => position,
            Transport::Playing { start } => (now - start).max(0.0),
        }
    }

    fn playing(self) -> bool {
        matches!(self, Transport::Playing { .. })
    }

    /// At `position`, playing or standing as before.
    fn moved(self, position: f64, now: f64) -> Transport {
        match self {
            Transport::Stopped(_) => Transport::Stopped(position),
            Transport::Playing { .. } => Transport::Playing { start: now - position },
        }
    }
}

impl Running {
    fn read(file: PathBuf, store: &dyn TimelineStore) -> Running {
        let (timeline, error) = match store.load(&file) {
            Ok(timeline) => (timeline, None),
            Err(error) => (Timeline::default(), Some(error)),
        };
        Running { file, timeline: Arc::new(timeline), revision: 0, transport: Transport::Stopped(0.0), on_air: false, unlocked: false, error }
    }

    fn locked(&self) -> bool {
        self.on_air && !self.unlocked
    }
}

impl Timelines {
    pub(super) fn new(store: Arc<dyn TimelineStore>) -> Timelines {
        Timelines { store, timelines: BTreeMap::new() }
    }

    /// The show's timelines are these scenes, with their files: new ones are read, the others stay as they are here
    /// (their files are written by this program only).
    pub(super) fn set_scenes(&mut self, scenes: impl Iterator<Item = (SceneId, PathBuf)>) {
        let mut before = std::mem::take(&mut self.timelines);
        for (scene, file) in scenes {
            let running = before.remove(&scene).unwrap_or_else(|| Running::read(file, &*self.store));
            if let Some(error) = running.error.as_ref().filter(|_| running.revision == 0) {
                log::warn!("timeline {}: {}", scene.as_str(), error);
            }
            self.timelines.insert(scene, running);
        }
    }

    /// Which ones are on air now, as `on_air` says: one that comes on air is locked.
    pub(super) fn set_on_air(&mut self, on_air: impl Fn(&SceneId) -> bool) {
        for (scene, running) in &mut self.timelines {
            running.on_air = on_air(scene);
            running.unlocked &= running.on_air;
        }
    }

    /// Carries out `command` on the timeline `scene`; `now`: the show clock's seconds. An error: why it did not.
    pub(super) fn command(&mut self, scene: &SceneId, command: TimelineCommand, now: f64) -> Result<(), String> {
        if let TimelineCommand::Edit { edits } = command {
            return self.edit(scene, edits);
        }
        let running = self.timelines.get_mut(scene).ok_or("there is no such timeline")?;
        let position = running.transport.position(now);
        match command {
            TimelineCommand::Play => running.transport = Transport::Playing { start: now - position },
            TimelineCommand::Stop => running.transport = Transport::Stopped(position),
            TimelineCommand::Seek { at } if at.is_finite() => running.transport = running.transport.moved(at.max(0.0), now),
            TimelineCommand::Seek { .. } => return Err("no such position".into()),
            TimelineCommand::Lock { locked } => running.unlocked = running.on_air && !locked,
            TimelineCommand::Edit { .. } => {}
        }
        Ok(())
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
        let edited = (*running.timeline).clone().edited(edits);
        if edited != *running.timeline {
            running.timeline = Arc::new(edited);
            running.revision += 1;
            self.store.save(&running.file, &running.timeline);
        }
        Ok(())
    }

    /// Everything about them when the show clock is at `now`.
    pub(super) fn views(&self, now: f64) -> Vec<TimelineView> {
        let view = |(scene, running): (&SceneId, &Running)| TimelineView {
            scene: scene.clone(),
            timeline: running.timeline.clone(),
            revision: running.revision,
            playing: running.transport.playing(),
            position: running.transport.position(now),
            on_air: running.on_air,
            locked: running.locked(),
            error: running.error.clone(),
        };
        self.timelines.iter().map(view).collect()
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

    fn edit(scene: &str) -> TimelineCommand {
        serde_json::from_value(json!({"do": "edit", "edits": [{"do": "putClip", "target": {"me": "A"}, "clip": {"id": 1, "start": 0, "length": 8, "scene": scene}}]})).unwrap()
    }

    /// The timelines "g/show" and "g/other", empty.
    fn timelines() -> (Timelines, Arc<MemoryTimelines>, SceneId) {
        let store = Arc::new(MemoryTimelines::default());
        let mut timelines = Timelines::new(store.clone());
        timelines.set_scenes(["g/show", "g/other"].map(|id| (SceneId::from(id), PathBuf::from(id))).into_iter());
        (timelines, store, "g/show".into())
    }

    fn view(timelines: &Timelines, now: f64) -> TimelineView {
        timelines.views(now).into_iter().find(|view| view.scene.as_str() == "g/show").unwrap()
    }

    #[test]
    fn plays_with_the_show_clock() {
        let (mut t, _, id) = timelines();
        let at = |t: &Timelines, now| (view(t, now).playing, view(t, now).position);
        assert_eq!(at(&t, 100.0), (false, 0.0), "stands until Play");
        t.command(&id, TimelineCommand::Play, 100.0).unwrap();
        assert_eq!(at(&t, 107.5), (true, 7.5));
        t.command(&id, TimelineCommand::Play, 107.5).unwrap();
        assert_eq!(at(&t, 108.0), (true, 8.0), "Play again changes nothing");
        t.command(&id, TimelineCommand::Seek { at: 60.0 }, 110.0).unwrap();
        assert_eq!(at(&t, 111.0), (true, 61.0), "goes on from there");
        t.command(&id, TimelineCommand::Stop, 112.0).unwrap();
        t.command(&id, TimelineCommand::Seek { at: -3.0 }, 112.0).unwrap();
        assert_eq!(at(&t, 500.0), (false, 0.0));
        assert!(t.command(&id, TimelineCommand::Seek { at: f64::NAN }, 0.0).is_err());
        assert!(t.command(&"g/none".into(), TimelineCommand::Play, 0.0).is_err());
    }

    #[test]
    fn leaving_the_air_does_not_stop_it() {
        let (mut t, _, id) = timelines();
        t.command(&id, TimelineCommand::Play, 0.0).unwrap();
        t.set_on_air(|_| true);
        t.set_on_air(|_| false);
        assert_eq!((view(&t, 9.0).playing, view(&t, 9.0).position), (true, 9.0));
    }

    #[test]
    fn on_air_it_is_locked() {
        let (mut t, store, id) = timelines();
        t.command(&id, edit("g/a"), 0.0).unwrap();
        assert_eq!((view(&t, 0.0).revision, store.saved("g/show").as_ref()), (1, Some(&*view(&t, 0.0).timeline)));
        t.command(&id, edit("g/a"), 0.0).unwrap();
        assert_eq!(view(&t, 0.0).revision, 1, "the same again is no change");
        t.command(&id, TimelineCommand::Lock { locked: false }, 0.0).unwrap();
        t.set_on_air(|_| true);
        assert!(view(&t, 0.0).locked, "unlocking it before does not count");
        assert!(t.command(&id, edit("g/b"), 0.0).unwrap_err().contains("locked"));
        t.command(&id, TimelineCommand::Play, 0.0).unwrap();
        t.command(&id, TimelineCommand::Lock { locked: false }, 0.0).unwrap();
        t.set_on_air(|_| true);
        t.command(&id, edit("g/b"), 0.0).unwrap();
        assert_eq!((view(&t, 0.0).revision, view(&t, 0.0).locked), (2, false), "unlocked: edits go on air");
        t.set_on_air(|_| false);
        t.set_on_air(|_| true);
        assert!(view(&t, 0.0).locked, "the next time it is locked again");
    }

    #[test]
    fn what_cannot_be_edited() {
        let (mut t, store, id) = timelines();
        assert!(t.command(&id, edit("g/other"), 0.0).unwrap_err().contains("cannot be a clip"));
        store.break_file("g/broken");
        t.command(&id, edit("g/a"), 0.0).unwrap();
        t.set_scenes(["g/show", "g/broken"].map(|id| (SceneId::from(id), PathBuf::from(id))).into_iter());
        assert_eq!(view(&t, 0.0).revision, 1, "a rescan leaves it as it is");
        assert!(t.command(&"g/broken".into(), edit("g/a"), 0.0).unwrap_err().contains("cannot be read"));
        assert_eq!(store.saved("g/broken"), None, "its file stays");
        assert!(t.command(&"g/other".into(), TimelineCommand::Play, 0.0).is_err(), "gone from the show");
    }
}
