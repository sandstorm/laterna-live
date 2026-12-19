//! The show clock: one tick per show frame, for every ME. One ME is the master (the one whose outputs set the
//! pace: a DeckLink card's clock, else the system clock at the show's frame rate) and advances the clock at the
//! start of each of its frames; the others wait for the next tick and render then. Or no ME is the master and a
//! thread advances it at the frame rate ("clock": "internal"). Sources are ticked with the tick, so a source
//! used by two MEs renders once per tick.
//!
//! When the master stops ticking (it hangs or ended), the first follower that has waited long enough advances the
//! clock itself, so the other MEs and their sources go on; the master's next tick takes over again.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::{Condvar, Mutex};
use std::time::{Duration, Instant};

use laterna_algo_frametime::Steady;

/// Frame periods without a tick after which the master counts as stopped.
const MASTER_LOST: u32 = 3;

/// A tick of the show clock: the same for every ME and source that renders it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Tick {
    pub n: u64,
    /// show time in seconds, evenly spaced (laterna_algo_frametime::Steady): what animations run on, not the moment a thread gets to render
    pub time: f64,
    /// since the tick before
    pub step: f64,
}

impl Tick {
    /// Frame `n` at `fps`.
    pub fn frame(n: u64, fps: f64) -> Tick {
        Tick { n, time: n as f64 / fps, step: 1.0 / fps }
    }
}

struct State {
    tick: Tick,
    steady: Steady,
    /// when the last tick came
    at: Instant,
    /// the last tick came from a follower: the master is gone, the followers keep the pace
    lost: bool,
}

pub struct Clock {
    epoch: Instant,
    state: Mutex<State>,
    cv: Condvar,
}

impl Default for Clock {
    fn default() -> Clock {
        let now = Instant::now();
        Clock { epoch: now, state: Mutex::new(State { tick: Tick::default(), steady: Steady::default(), at: now, lost: false }), cv: Condvar::new() }
    }
}

impl Clock {
    /// The next tick (the master, at the start of its frame).
    pub fn advance(&self, period: Duration) -> Tick {
        self.step(&mut self.state.lock(), period, false)
    }

    fn step(&self, s: &mut State, period: Duration, lost: bool) -> Tick {
        s.at = Instant::now();
        let before = s.steady.time();
        let time = s.steady.advance((s.at - self.epoch).as_secs_f64(), period.as_secs_f64());
        s.tick = Tick { n: s.tick.n + 1, time, step: time - before };
        s.lost = lost;
        self.cv.notify_all();
        s.tick
    }

    pub fn now(&self) -> u64 {
        self.state.lock().tick.n
    }

    /// Waits for a tick after `last` (a follower). Without one for MASTER_LOST frame periods (the master stopped) it
    /// advances the clock itself, from then on every `period` until the master ticks again.
    pub fn wait_after(&self, last: u64, period: Duration) -> Tick {
        let mut s = self.state.lock();
        while s.tick.n <= last {
            let due = s.at + if s.lost { period } else { period * MASTER_LOST };
            let now = Instant::now();
            if now >= due {
                return self.step(&mut s, period, true);
            }
            self.cv.wait_for(&mut s, due - now);
        }
        s.tick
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
                    clock.advance(period);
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

/// The internal show clock's thread, while no ME drives the clock: stopped and joined when dropped.
pub struct ClockThread {
    thread: Option<std::thread::JoinHandle<()>>,
    stop: Arc<AtomicBool>,
}

impl ClockThread {
    pub fn start(clock: &Arc<Clock>, fps: f64) -> ClockThread {
        let stop = Arc::new(AtomicBool::new(false));
        ClockThread { thread: Some(clock.run_internal(fps, stop.clone())), stop }
    }
}

impl Drop for ClockThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn followers_wait_for_the_next_tick() {
        let c = Arc::new(Clock::default());
        let c2 = c.clone();
        let t = std::thread::spawn(move || c2.wait_after(0, Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(20));
        let tick = c.advance(Duration::from_millis(20));
        assert_eq!(tick.n, 1);
        assert_eq!(t.join().unwrap(), tick, "the same time for both");
        let stop = Arc::new(AtomicBool::new(false));
        let h = c.run_internal(200.0, stop.clone());
        let t = c.wait_after(1, Duration::from_secs(1));
        assert!(t.n > 1);
        stop.store(true, Ordering::Relaxed);
        h.join().unwrap();
    }

    /// The master stops: two followers keep the clock going at about the frame rate (one tick per period, not one
    /// each); the master takes over again with its next tick.
    #[test]
    fn followers_keep_the_clock_going_without_the_master() {
        let c = Arc::new(Clock::default());
        let period = Duration::from_millis(20);
        c.advance(period);
        let start = Instant::now();
        let follow = || {
            let c = c.clone();
            std::thread::spawn(move || {
                let mut last = 1;
                while start.elapsed() < Duration::from_millis(600) {
                    let t = c.wait_after(last, period).n;
                    assert!(t > last, "always a new tick");
                    last = t;
                }
            })
        };
        let (a, b) = (follow(), follow());
        a.join().unwrap();
        b.join().unwrap();
        let n = c.now();
        // 600 ms: 3 periods until the master counts as lost, then one tick per period (30 at most; a busy machine: fewer)
        assert!((8..=32).contains(&n), "{} ticks", n);
        assert_eq!(c.advance(period).n, n + 1);
        assert!(!c.state.lock().lost, "the master is back");
    }
}
