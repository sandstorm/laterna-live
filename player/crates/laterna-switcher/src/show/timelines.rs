//! `LiveTimelines`: the timelines as the sources that show them read them in every frame: what is in each one, and where it
//! is on the show clock. The command loop alone changes them.

use std::collections::BTreeMap;
use std::sync::Arc;

use arc_swap::{ArcSwap, ArcSwapOption};
use laterna_core::api::command::SceneId;
use laterna_core::show::timeline::Timeline;

use crate::clock::{Clock, Tick};

/// Where a timeline is. It goes on with the show clock, whether it is on air or not.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Transport {
    /// stands at these seconds
    Stopped(f64),
    /// plays: its start was at these seconds of the show clock
    Playing { start: f64 },
}

impl Transport {
    /// Its position when the show clock is at `now`.
    pub fn position(self, now: f64) -> f64 {
        match self {
            Transport::Stopped(position) => position,
            Transport::Playing { start } => (now - start).max(0.0),
        }
    }

    pub fn playing(self) -> bool {
        matches!(self, Transport::Playing { .. })
    }

    /// At `position`, playing or standing as before.
    pub fn moved(self, position: f64, now: f64) -> Transport {
        match self {
            Transport::Stopped(_) => Transport::Stopped(position),
            Transport::Playing { .. } => Transport::Playing { start: now - position },
        }
    }
}

/// A timeline and where it is.
#[derive(Clone, PartialEq, Debug)]
pub struct LiveTimeline {
    pub timeline: Arc<Timeline>,
    pub transport: Transport,
}

#[derive(Default)]
pub struct LiveTimelines {
    /// the show clock (none before the switcher started: its time is 0)
    clock: ArcSwapOption<Clock>,
    timelines: ArcSwap<BTreeMap<SceneId, LiveTimeline>>,
}

impl LiveTimelines {
    pub fn set_clock(&self, clock: Arc<Clock>) {
        self.clock.store(Some(clock));
    }

    /// The show clock's last tick.
    pub fn tick(&self) -> Tick {
        self.clock.load().as_ref().map(|clock| clock.tick()).unwrap_or_default()
    }

    pub fn set(&self, timelines: BTreeMap<SceneId, LiveTimeline>) {
        self.timelines.store(Arc::new(timelines));
    }

    /// The timeline `scene` as it is now (None: gone from the show).
    pub fn get(&self, scene: &SceneId) -> Option<LiveTimeline> {
        self.timelines.load().get(scene).cloned()
    }
}
