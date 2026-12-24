//! `ShowTime`: the show clock between its ticks. A tick's time is even, the moment its thread gets to run is not: the
//! difference to the wall clock is smoothed.

use laterna_core::show::show_seconds::ShowSeconds;
use std::time::Instant;

use crate::clock::Tick;

/// A difference more than this (seconds) beside is a jump of the show clock, not a late thread.
const JUMP: f64 = 0.2;

pub(crate) struct ShowTime {
    epoch: Instant,
    last: Option<u64>,
    /// the show clock minus the wall clock since `epoch`, seconds
    offset: f64,
}

impl ShowTime {
    pub(crate) fn new(epoch: Instant) -> ShowTime {
        ShowTime { epoch, last: None, offset: 0.0 }
    }

    /// The show clock's seconds at `now`; `tick`: its last one, which came at `at`.
    pub(crate) fn at(&mut self, now: Instant, tick: Tick, at: Instant) -> ShowSeconds {
        if self.last != Some(tick.n) {
            let measured = tick.seconds().as_f64() - self.since_epoch(at);
            let smooth = self.last.is_some() && (measured - self.offset).abs() < JUMP;
            self.offset += (measured - self.offset) * if smooth { 0.05 } else { 1.0 };
            self.last = Some(tick.n);
        }
        ShowSeconds(self.since_epoch(now) + self.offset)
    }

    fn since_epoch(&self, moment: Instant) -> f64 {
        moment.saturating_duration_since(self.epoch).as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_algo_frametime::FrameRate;
    use std::time::Duration;

    #[test]
    fn goes_on_between_ticks_and_evenly() {
        let epoch = Instant::now();
        let ms = |ms: f64| epoch + Duration::from_secs_f64(ms / 1000.0);
        let mut time = ShowTime::new(epoch);
        let rate = FrameRate::per_second(50);
        assert!((time.at(ms(107.0), Tick::frame(0, rate), ms(100.0)).as_f64() - 0.007).abs() < 1e-6);
        // ticks that come up to 6 ms late move it by a small part of that
        for n in 1..500u64 {
            let late = if n % 3 == 0 { 6.0 } else { 0.0 };
            let at = 100.0 + 20.0 * n as f64 + late;
            let seconds = time.at(ms(at + 5.0), Tick::frame(n, rate), ms(at)).as_f64();
            let even = (at + 5.0 - 100.0) / 1000.0;
            assert!((seconds - even).abs() < 0.004, "{n}: {seconds} {even}");
        }
        // the clock jumped
        assert!((time.at(ms(20000.0), Tick::frame(5000, rate), ms(20000.0)).as_f64() - 100.0).abs() < 1e-6);
    }
}
