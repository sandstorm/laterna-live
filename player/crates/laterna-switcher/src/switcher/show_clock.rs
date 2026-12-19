//! `ShowClock`: the show clock as the command loop keeps it: its frame rate, and who advances it.

use std::sync::Arc;

use crate::clock::{Clock, ClockRole, ClockThread, FrameRate};

/// The show clock, its frame rate and who advances it.
pub(super) struct ShowClock {
    /// The show's frame rate now: the internal clock's, and the MEs' without a rate of their own. Set at the start,
    /// by a routing's frame rate and by an output display's refresh rate (`OutputCommand::ShowRate`).
    frame_rate: FrameRate,
    /// The clock the MEs pace by.
    clock: Arc<Clock>,
    /// The ME that advances the clock (its outputs' pace). `None`: the internal clock (`thread`) does.
    leader: Option<usize>,
    /// The internal clock's thread. `None` when an ME leads, and once stopped (closing).
    thread: Option<ClockThread>,
}

impl ShowClock {
    pub(super) fn new(frame_rate: FrameRate, clock: Arc<Clock>, leader: Option<usize>, thread: Option<ClockThread>) -> ShowClock {
        ShowClock { frame_rate, clock, leader, thread }
    }

    pub(super) fn frame_rate(&self) -> FrameRate {
        self.frame_rate
    }

    pub(super) fn clock(&self) -> &Arc<Clock> {
        &self.clock
    }

    /// The internal clock advances the show (no ME leads).
    pub(super) fn internal(&self) -> bool {
        self.thread.is_some()
    }

    /// ME `me` advances the clock, or follows it.
    pub(super) fn role(&self, me: usize) -> ClockRole {
        if self.leader == Some(me) { ClockRole::Leader } else { ClockRole::Follower }
    }

    /// The show runs at `fps` from now on (the internal clock started again at that rate).
    pub(super) fn set_frame_rate(&mut self, fps: FrameRate) {
        self.frame_rate = fps;
        if self.thread.take().is_some() {
            self.thread = Some(ClockThread::start(&self.clock, fps));
        }
    }

    /// The internal clock stops (after the MEs closed: one that follows it waits for its ticks).
    pub(super) fn stop(&mut self) {
        self.thread = None;
    }
}
