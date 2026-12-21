//! `FreshFrames`: whether who shows sources waits a moment for the frames it just asked them for. Without waiting it gets the ones
//! before, and the picture is a frame later than the sound that moves it. Sources too slow for that are not waited for:
//! then their frames come one later, but evenly.

use std::time::{Duration, Instant};

use laterna_algo_frametime::Cost;

use super::source_thread::SourceThread;

/// The part of the wait the sources may need on average, to be waited for (again): a frame that takes longer now and then fits too.
const BEGIN: f64 = 0.6;
/// After a frame that did not come in time.
const PAUSE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct FreshFrames {
    waits: bool,
    paused_until: Option<Instant>,
}

impl FreshFrames {
    /// Waits until `sources` have the frame they were asked for last, `limit` at most.
    pub fn wait<'a>(&mut self, sources: impl Iterator<Item = &'a SourceThread>, limit: Duration) {
        let sources: Vec<&SourceThread> = sources.collect();
        let now = Instant::now();
        if !self.decide(sources.iter().filter_map(|source| source.cost()).map(needs).sum(), limit, now) {
            return;
        }
        // (without the GPU turn: the sources need it)
        let came = laterna_base_gl::without_turn(|| sources.iter().all(|source| source.wait_for_frame(now + limit)));
        if !came {
            self.missed(now);
        }
    }

    /// Whether sources that need `needs` for a frame are waited for.
    fn decide(&mut self, needs: Duration, limit: Duration, now: Instant) -> bool {
        if self.paused_until.is_some_and(|until| now < until) {
            return false;
        }
        self.paused_until = None;
        // (one that is waited for may need all of it: else it would change to and fro)
        self.waits = needs <= if self.waits { limit } else { limit.mul_f64(BEGIN) };
        self.waits
    }

    fn missed(&mut self, now: Instant) {
        self.waits = false;
        self.paused_until = Some(now + PAUSE);
    }
}

/// What a source needs for a frame: the GPU may work on it longer than its thread does.
fn needs(cost: Cost) -> Duration {
    cost.gpu.map_or(cost.mean, |gpu| gpu.max(cost.mean))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_sources_are_not_waited_for() {
        let ms = Duration::from_millis;
        let (mut fresh, now) = (FreshFrames::default(), Instant::now());
        assert!(!fresh.decide(ms(8), ms(10), now), "too close");
        assert!(fresh.decide(ms(5), ms(10), now));
        assert!(fresh.decide(ms(8), ms(10), now), "it goes on");
        assert!(!fresh.decide(ms(11), ms(10), now));
        assert!(fresh.decide(ms(5), ms(10), now));
        fresh.missed(now);
        assert!(!fresh.decide(ms(5), ms(10), now + ms(4900)), "a pause after a miss");
        assert!(fresh.decide(ms(5), ms(10), now + ms(5100)));
    }
}
