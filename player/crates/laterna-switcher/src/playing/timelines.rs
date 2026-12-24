//! `LiveTimelines`: the timelines (`PlayingTimelines`) as the command loop hands them to the threads that show and play them, and
//! the show clock they go by. The command loop alone sets them.

use laterna_show_timeline::PlayingTimeline;
use laterna_show_timeline::PlayingTimelines;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use arc_swap::{ArcSwap, ArcSwapOption};
use laterna_show_types::time::ShowSeconds;
use laterna_show_types::ids::SceneId;

use crate::clock::{Clock, Tick};

#[derive(Default)]
pub struct LiveTimelines {
    /// the show clock (none before the switcher started: its time is 0)
    clock: ArcSwapOption<Clock>,
    timelines: ArcSwap<PlayingTimelines>,
    /// those that may play soon: on an ME's program or preview, or open in an editor
    near: ArcSwap<BTreeSet<SceneId>>,
}

impl LiveTimelines {
    pub fn set_clock(&self, clock: Arc<Clock>) {
        self.clock.store(Some(clock));
    }

    /// The show clock's last tick.
    pub fn tick(&self) -> Tick {
        self.clock.load().as_ref().map(|clock| clock.tick()).unwrap_or_default()
    }

    /// The show clock's last tick, and when it came (None: before the switcher started).
    pub fn last_tick(&self) -> Option<(Tick, Instant)> {
        self.clock.load().as_ref().map(|clock| clock.last())
    }

    /// The show clock now, in seconds.
    pub fn seconds(&self) -> ShowSeconds {
        self.clock.load().as_ref().map(|clock| clock.seconds()).unwrap_or_default()
    }

    /// All of them as they are now.
    pub fn all(&self) -> Arc<PlayingTimelines> {
        self.timelines.load_full()
    }

    pub fn set(&self, timelines: PlayingTimelines) {
        self.timelines.store(Arc::new(timelines));
    }

    /// The timelines that may play soon (besides those that play): on an ME's program or preview, or open in an editor. Only
    /// their songs are kept in memory.
    pub fn near(&self) -> Arc<BTreeSet<SceneId>> {
        self.near.load_full()
    }

    pub fn set_near(&self, near: BTreeSet<SceneId>) {
        if **self.near.load() != near {
            self.near.store(Arc::new(near));
        }
    }

    /// The timeline `scene` as it is now (None: gone from the show).
    pub fn get(&self, scene: &SceneId) -> Option<PlayingTimeline> {
        self.timelines.load().get(scene).cloned()
    }
}
