//! The show clock: one tick per show frame, for every ME. One ME is the master (the one whose outputs set the
//! pace: a DeckLink card's clock, else the system clock at the show's frame rate) and advances the clock at the
//! start of each of its frames; the others wait for the next tick and render then. Or no ME is the master and a
//! thread advances it at the frame rate ("clock": "internal"). Sources are ticked with the tick, so a source
//! used by two MEs renders once per tick.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Clock {
    tick: Mutex<u64>,
    cv: Condvar,
}

impl Clock {
    /// The next tick (the master, at the start of its frame).
    pub fn advance(&self) -> u64 {
        let mut t = self.tick.lock().unwrap();
        *t += 1;
        self.cv.notify_all();
        *t
    }

    pub fn now(&self) -> u64 {
        *self.tick.lock().unwrap()
    }

    /// Waits for a tick after `last` (a follower); after `timeout` without one (the master stopped), the current
    /// one.
    pub fn wait_after(&self, last: u64, timeout: Duration) -> u64 {
        let t = self.tick.lock().unwrap();
        let (t, _) = self.cv.wait_timeout_while(t, timeout, |t| *t <= last).unwrap();
        *t
    }

    /// Advances the clock at `fps` on a thread until `stop` is set (the internal clock).
    pub fn run_internal(self: &Arc<Self>, fps: f64, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
        let clock = self.clone();
        std::thread::Builder::new()
            .name("show clock".into())
            .spawn(move || {
                let period = Duration::from_secs_f64(1.0 / fps.max(1.0));
                let mut next = Instant::now();
                while !stop.load(Ordering::Relaxed) {
                    clock.advance();
                    next += period;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else if now - next > period {
                        next = now;
                    }
                }
            })
            .expect("show clock thread")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn followers_wait_for_the_next_tick() {
        let c = Arc::new(Clock::default());
        assert_eq!(c.wait_after(0, Duration::from_millis(1)), 0, "no tick yet: times out");
        let c2 = c.clone();
        let t = std::thread::spawn(move || c2.wait_after(0, Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(c.advance(), 1);
        assert_eq!(t.join().unwrap(), 1);
        let stop = Arc::new(AtomicBool::new(false));
        let h = c.run_internal(200.0, stop.clone());
        let t = c.wait_after(1, Duration::from_secs(1));
        assert!(t > 1);
        stop.store(true, Ordering::Relaxed);
        h.join().unwrap();
    }
}
