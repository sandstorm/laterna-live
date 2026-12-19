//! Pictures that were due on air and did not come, counted once a second over the last minute.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const MINUTE: Duration = Duration::from_secs(60);

/// Pictures that were due on air and did not come (the ME missed its time, or the patch was not done with its frame),
/// over the last minute.
#[derive(Clone, Default, Debug)]
pub struct Drops {
    seconds: VecDeque<(Instant, u32)>,
    /// what the last ones came from
    cause: String,
    /// since the start: all of them, and how many times (once a second) they were counted
    total: u64,
    seconds_seen: u64,
}

impl Drops {
    pub fn add(&mut self, now: Instant, n: u32, cause: String) {
        self.total += n as u64;
        self.seconds_seen += 1;
        self.seconds.retain(|(t, _)| now - *t < MINUTE);
        if n > 0 {
            self.seconds.push_back((now, n));
            self.cause = cause;
        }
    }
    /// What the last ones came from.
    pub fn cause(&self) -> &str {
        &self.cause
    }
    /// All of them since the start.
    pub fn total(&self) -> u64 {
        self.total
    }
    /// How many times (once a second) they were counted.
    pub fn seconds_seen(&self) -> u64 {
        self.seconds_seen
    }
    /// How many in the last minute.
    pub fn last_minute(&self, now: Instant) -> u32 {
        let recent = self.seconds.iter().filter(|(t, _)| now.saturating_duration_since(*t) < MINUTE);
        recent.map(|(_, n)| n).sum()
    }
    /// Each second of the last minute, the oldest first.
    pub fn recent(&self, now: Instant) -> Vec<u32> {
        let mut per_second = vec![0; 60];
        for (t, n) in &self.seconds {
            let ago = now.saturating_duration_since(*t).as_secs() as usize;
            if ago < per_second.len() {
                per_second[59 - ago] += n;
            }
        }
        per_second
    }
    /// How long ago the last one came (None: none in the last minute).
    pub fn last(&self, now: Instant) -> Option<Duration> {
        let ago = self.seconds.back().map(|(t, _)| now.saturating_duration_since(*t));
        ago.filter(|ago| *ago < MINUTE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_of_the_last_minute() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut d = Drops::default();
        d.add(s(0), 0, "nothing".into());
        assert_eq!((d.last_minute(s(1)), d.last(s(1))), (0, None));
        d.add(s(1), 2, "a".into());
        d.add(s(30), 1, "b".into());
        d.add(s(31), 0, "c".into());
        assert_eq!((d.last_minute(s(40)), d.last(s(40)), d.cause.as_str()), (3, Some(Duration::from_secs(10)), "b"));
        let r = d.recent(s(31));
        assert_eq!((r.len(), r[58], r[29], r.iter().sum::<u32>()), (60, 1, 2, 3));
        assert_eq!(d.last_minute(s(62)), 1, "the first are over a minute old");
        assert_eq!((d.last_minute(s(95)), d.last(s(95))), (0, None));
    }
}
