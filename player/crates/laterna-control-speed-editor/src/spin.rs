//! How far the wheel turned, from what it reports in its relative mode.
//!
//! There the wheel does not count how far it turned: it says how fast it turns, signed, and only when that changes (zabique's
//! speed-editor-key-remapper, Core.cs: "about 31,700 = one turn per second, sent only when it changes"; silent for longer than
//! 50 ms, it stopped). Taken as steps, as at first, a turn was thousands of steps: the owner found JOG and SCRL far too fast. So the
//! speed is added up over time here, into degrees. `LATERNA_SPEED_EDITOR_RAW=1` logs every wheel report, to check this on a device.

use std::time::{Duration, Instant};

/// The value the wheel reports while it turns once a second.
const PER_TURN_A_SECOND: f64 = 31_700.0;
/// Silent for longer than this, it has stopped (no report says 0 when it does).
const STOPPED_AFTER: Duration = Duration::from_millis(50);

/// The wheel's speed as last reported, and the degrees it turned so far (clockwise positive).
#[derive(Debug)]
pub struct Spin {
    turns_a_second: f64,
    reported: Instant,
    counted: Instant,
    degrees: f64,
}

impl Spin {
    pub fn new(now: Instant) -> Spin {
        Spin { turns_a_second: 0.0, reported: now, counted: now, degrees: 0.0 }
    }

    /// The wheel reported `value` at `at`.
    pub fn report(&mut self, value: i32, at: Instant) {
        self.count(at);
        self.turns_a_second = f64::from(value) / PER_TURN_A_SECOND;
        self.reported = at;
    }

    /// Counts the turning up to `now`: at the last speed, at most `STOPPED_AFTER` past the last report.
    pub fn count(&mut self, now: Instant) {
        let until = now.min(self.reported + STOPPED_AFTER);
        if until > self.counted {
            self.degrees += self.turns_a_second * 360.0 * (until - self.counted).as_secs_f64();
        }
        self.counted = self.counted.max(now);
    }

    /// The whole degrees turned so far.
    pub fn degrees(&self) -> i64 {
        self.degrees.round() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// A turn a second, reported every 20 ms for half a second: half a turn; then silent: it stopped.
    #[test]
    fn speed_over_time_is_degrees() {
        let start = Instant::now();
        let mut spin = Spin::new(start);
        for k in 0..25 {
            spin.report(31_700, start + 20 * k * MS);
        }
        spin.report(0, start + 500 * MS);
        spin.count(start + 2000 * MS);
        assert_eq!(spin.degrees(), 180);
    }

    /// A report and then silence: it counts 50 ms, not for ever; back is negative.
    #[test]
    fn silence_is_standing_still() {
        let start = Instant::now();
        let mut spin = Spin::new(start);
        spin.report(-31_700, start);
        spin.count(start + 10 * MS);
        spin.count(start + 1000 * MS);
        assert_eq!(spin.degrees(), -18);
    }
}
