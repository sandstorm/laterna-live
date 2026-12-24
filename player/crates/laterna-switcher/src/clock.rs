//! The show clock: one tick per show frame, for every ME. The leader ME (whose outputs set the pace: a DeckLink
//! card's clock, else the system clock) advances it at the start of each of its frames; the others wait for the next
//! tick. Or a `ClockThread` advances it at the frame rate ("reference": "internal"). A tick's time is a frame number at
//! the frame rate (`FrameTime`), kept with the wall clock in whole frames (`Steady`).

use laterna_core::show::show_seconds::ShowSeconds;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use parking_lot::{Condvar, Mutex};

pub use laterna_algo_frametime::{FrameTime, FrameRate};
use laterna_algo_frametime::Steady;

/// Frame periods without a tick after which the leader counts as stopped.
const LEADER_LOST: u32 = 3;

/// An ME's part in the show clock: it advances it at the start of each of its frames (`Leader`: the reference ME),
/// or waits for its ticks (`Follower`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClockRole {
    Leader,
    Follower,
}

/// A tick of the show clock: the same for every ME and source that renders it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tick {
    /// ticks so far
    pub n: u64,
    /// the show's frame: what animations run on, not the moment a thread gets to render
    pub at: FrameTime,
}

impl Default for Tick {
    fn default() -> Tick {
        Tick { n: 0, at: FrameTime::new(0, FrameRate::default()) }
    }
}

impl Tick {
    /// Tick `n` at frame `n` of `rate`.
    pub fn frame(n: u64, rate: FrameRate) -> Tick {
        Tick { n, at: FrameTime::new(n as i64, rate) }
    }

    /// The show's time in seconds.
    pub fn seconds(&self) -> ShowSeconds {
        ShowSeconds(self.at.seconds())
    }
}

struct State {
    tick: Tick,
    steady: Steady,
    /// when the last tick came
    at: Instant,
    /// the last tick came from a follower: the leader is gone, the followers keep the pace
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
    /// The next tick (the leader, at the start of its frame).
    pub fn advance(&self, rate: FrameRate) -> Tick {
        self.step(&mut self.state.lock(), rate, false)
    }

    fn step(&self, s: &mut State, rate: FrameRate, lost: bool) -> Tick {
        s.at = Instant::now();
        let at = s.steady.advance(s.at - self.epoch, rate);
        s.tick = Tick { n: s.tick.n + 1, at };
        s.lost = lost;
        self.cv.notify_all();
        s.tick
    }

    /// The last tick.
    pub fn tick(&self) -> Tick {
        self.state.lock().tick
    }

    /// The last tick, and when it came.
    pub fn last(&self) -> (Tick, Instant) {
        let state = self.state.lock();
        (state.tick, state.at)
    }

    /// The show's time now, in seconds: the last tick's.
    pub fn seconds(&self) -> ShowSeconds {
        self.tick().seconds()
    }

    pub fn now(&self) -> u64 {
        self.state.lock().tick.n
    }

    /// Waits for a tick after `last` (a follower). Without one for LEADER_LOST frame periods (the leader stopped) it
    /// advances the clock itself, from then on every period of `rate` until the leader ticks again.
    pub fn wait_after(&self, last: u64, rate: FrameRate) -> Tick {
        let period = rate.period();
        let mut s = self.state.lock();
        while s.tick.n <= last {
            let due = s.at + if s.lost { period } else { period * LEADER_LOST };
            let now = Instant::now();
            if now >= due {
                return self.step(&mut s, rate, true);
            }
            self.cv.wait_for(&mut s, due - now);
        }
        s.tick
    }

    /// Advances the clock at `rate` on a thread until `stop` is set (the internal clock). Frame k is due k periods
    /// after the start, computed from k; a thread too far behind starts over.
    pub fn run_internal(self: &Arc<Self>, rate: FrameRate, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
        let clock = self.clone();
        std::thread::Builder::new()
            .name("show clock".into())
            .spawn(move || {
                let (mut start, mut k) = (Instant::now(), 0);
                while !stop.load(Ordering::Relaxed) {
                    clock.advance(rate);
                    k += 1;
                    let next = start + FrameTime::new(k, rate).since_zero();
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else if now - next > rate.period() {
                        (start, k) = (now, 0);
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
    pub fn start(clock: &Arc<Clock>, rate: FrameRate) -> ClockThread {
        let stop = Arc::new(AtomicBool::new(false));
        ClockThread { thread: Some(clock.run_internal(rate, stop.clone())), stop }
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
    use std::time::Duration;

    #[test]
    fn followers_wait_for_the_next_tick() {
        let c = Arc::new(Clock::default());
        let c2 = c.clone();
        let t = std::thread::spawn(move || c2.wait_after(0, FrameRate::new(1, 5)));
        std::thread::sleep(Duration::from_millis(20));
        let tick = c.advance(FrameRate::per_second(50));
        assert_eq!(tick.n, 1);
        assert_eq!(t.join().unwrap(), tick, "the same time for both");
        let stop = Arc::new(AtomicBool::new(false));
        let h = c.run_internal(FrameRate::per_second(200), stop.clone());
        let t = c.wait_after(1, FrameRate::per_second(1));
        assert!(t.n > 1);
        stop.store(true, Ordering::Relaxed);
        h.join().unwrap();
    }

    /// The leader stops: two followers keep the clock going at about the frame rate (one tick per period, not one
    /// each); the leader takes over again with its next tick.
    #[test]
    fn followers_keep_the_clock_going_without_the_leader() {
        let c = Arc::new(Clock::default());
        let period = FrameRate::per_second(50);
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
        // 600 ms: 3 periods until the leader counts as lost, then one tick per period (30 at most; a busy machine: fewer)
        assert!((8..=32).contains(&n), "{} ticks", n);
        assert_eq!(c.advance(period).n, n + 1);
        assert!(!c.state.lock().lost, "the leader is back");
    }
}
