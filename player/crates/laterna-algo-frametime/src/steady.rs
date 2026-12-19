//! The show's frames, kept with the wall clock. A frame's moment on screen is a whole number of frame periods after
//! the one before it, but the moment its thread gets to render wanders by milliseconds; a patch that reads the wall
//! clock there moves in uneven steps (judder) although no frame is dropped. `Steady` turns "now" at each frame into
//! the next frame number (`FrameTime`), one per frame, and still stays with the wall clock:
//!   - jitter and a single late frame change nothing (the outputs' queues even it out);
//!   - a lasting offset of more than half a period (a frame lost, a card or display clock a little off) is made up by one
//!     frame skipped or shown twice;
//!   - frames that stay late (an overloaded machine) or a long stall: the frames follow in whole periods.
//!
//! It never goes back (a video would seek).

use std::time::Duration;

use crate::frame_rate::{FrameTime, FrameRate};

/// Frames in a row that must be more than half a period off before a frame is skipped or repeated.
const PATIENCE: u32 = 10;

#[derive(Default)]
pub struct Steady {
    /// the last frame and its "now" (seconds); None before the first
    last: Option<(FrameTime, f64)>,
    /// the wall clock's seconds at frame 0
    offset: f64,
    /// frames in a row that came late
    late: u32,
    /// frames in a row that were more than half a period off
    off: u32,
}

impl Steady {
    /// The last frame (frame 0 before the first).
    pub fn frame(&self) -> Option<FrameTime> {
        self.last.map(|l| l.0)
    }

    /// The next frame. `wall`: now (on any clock that does not jump), `rate`: the frame rate it is meant to have
    /// (another one than before: the frame nearest the same moment at the new rate).
    pub fn advance(&mut self, wall: Duration, rate: FrameRate) -> FrameTime {
        let w = wall.as_secs_f64();
        let Some((at, last)) = self.last else {
            self.offset = w;
            return self.put(FrameTime::new(0, rate), w);
        };
        let at = if at.rate == rate {
            at
        } else {
            let to = FrameTime::nearest(rate, at.seconds());
            self.offset += at.seconds() - to.seconds();
            to
        };
        let p = rate.period().as_secs_f64();
        self.late = if w - last > 1.5 * p { self.late + 1 } else { 0 };
        // how far the wall clock is ahead of the next frame's moment
        let ahead = w - (self.offset + at.plus(1).seconds());
        self.off = if ahead.abs() > 0.5 * p { self.off + 1 } else { 0 };
        let next = if ahead > 0.5 * p && (self.late >= 2 || ahead > 5.0 * p) {
            // behind for good: as many whole periods as went by
            FrameTime::nearest(rate, w - self.offset).frame.max(at.frame + 1)
        } else if ahead.abs() > 3.0 * p || self.off >= PATIENCE {
            self.off = 0;
            if ahead > 0.0 {
                at.frame + 2
            } else {
                at.frame
            }
        } else {
            at.frame + 1
        };
        self.put(FrameTime::new(next, rate), w)
    }

    fn put(&mut self, at: FrameTime, wall: f64) -> FrameTime {
        self.last = Some((at, wall));
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: FrameRate = FrameRate::per_second(50);
    const P: f64 = 0.02;

    /// Feeds frames at these moments (seconds); their frames.
    fn run(s: &mut Steady, walls: impl Iterator<Item = f64>, rate: FrameRate) -> Vec<FrameTime> {
        walls.map(|w| s.advance(Duration::from_secs_f64(w), rate)).collect()
    }
    fn steps(t: &[FrameTime]) -> Vec<i64> {
        t.windows(2).map(|w| w[1].frame - w[0].frame).collect()
    }
    /// a repeatable jitter of ± `by`
    fn jitter(k: usize, by: f64) -> f64 {
        ((k as f64 * 12.9898).sin() * 43758.5453).fract() * by
    }

    #[test]
    fn jitter_and_single_late_frames_do_not_show() {
        let mut s = Steady::default();
        // ± 6 ms, and every 100th frame 25 ms late (the next ones catch up)
        let t = run(&mut s, (0..5000).map(|k| 100.0 + k as f64 * P + jitter(k, 0.006) + if k % 100 == 99 { 0.025 } else { 0.0 }), R);
        assert!(steps(&t).iter().all(|d| *d == 1), "every step one frame");
        assert_eq!(t[4999], FrameTime::new(4999, R));
    }

    #[test]
    fn a_clock_a_little_off_is_followed() {
        // a card 100 ppm fast, a display at 59.94 where 60 was meant, for ten minutes
        for (real, rate) in [(0.02 * 0.9999, R), (1.0 / 59.94, FrameRate::per_second(60))] {
            let mut s = Steady::default();
            let n = 30_000;
            let t = run(&mut s, (0..n).map(|k| k as f64 * real + jitter(k, 0.001)), rate);
            let p = rate.period().as_secs_f64();
            let worst = t.iter().enumerate().map(|(k, t)| (t.seconds() - k as f64 * real).abs()).fold(0.0, f64::max);
            assert!(worst < 1.5 * p, "{}: never further off than {}", rate, worst);
            let d = steps(&t);
            assert!(d.iter().all(|d| (0..=2).contains(d)), "a frame skipped or repeated at most");
            let drift = (n as f64 * real - n as f64 * p).abs() / p;
            assert!((d.iter().filter(|d| **d != 1).count() as f64) <= drift + 2.0, "{}: one correction per period of drift", rate);
        }
    }

    #[test]
    fn a_lost_frame_is_made_up_by_one_skip() {
        let mut s = Steady::default();
        let t = run(&mut s, (0..1000).map(|k| k as f64 * P + if k > 300 { P } else { 0.0 } + jitter(k, 0.002)), R);
        let d = steps(&t);
        assert_eq!(d.iter().filter(|d| **d == 2).count(), 1);
        assert!(d.iter().all(|d| *d == 1 || *d == 2));
        assert_eq!(t[999].frame, 1000, "made up");
    }

    #[test]
    fn another_rate_than_meant_stays_with_the_wall_clock() {
        // a 60 Hz display where 50 was meant, 50 where 60 was meant
        for (real, rate) in [(1.0 / 60.0, R), (0.02, FrameRate::per_second(60))] {
            let mut s = Steady::default();
            let t = run(&mut s, (0..3000).map(|k| k as f64 * real), rate);
            assert!(steps(&t).iter().all(|d| *d >= 0), "never back");
            assert!(t.iter().enumerate().all(|(k, t)| (t.seconds() - k as f64 * real).abs() < 0.1), "with the wall clock");
        }
    }

    #[test]
    fn overload_and_stalls_follow_the_wall_clock() {
        // 25, 12 and 7 frames a second where 50 were meant: no slow motion
        for real in [0.04, 0.083, 0.143] {
            let mut s = Steady::default();
            let t = run(&mut s, (0..200).map(|k| k as f64 * real), R);
            assert!(t.iter().enumerate().all(|(k, t)| (t.seconds() - k as f64 * real).abs() < 0.05 + P), "{}", real);
        }
        // a stall of two seconds: caught up at once, then one frame per frame again
        let mut s = Steady::default();
        let t = run(&mut s, (0..400).map(|k| k as f64 * P + if k >= 200 { 2.0 } else { 0.0 }), R);
        assert_eq!(t[200].frame, 300);
        assert!(steps(&t[200..]).iter().all(|d| *d == 1));
        // another frame rate on the way: the frame nearest the same moment (half a frame off at most), then frames of
        // the new one
        let last = s.frame().unwrap();
        let r25 = FrameRate::per_second(25);
        let next = s.advance(Duration::from_secs_f64(400.0 * P + 2.0), r25);
        assert_eq!(next.rate, r25);
        assert!((next.seconds() - last.seconds() - 0.04).abs() <= 0.02 + 1e-9);
        assert_eq!(s.advance(Duration::from_secs_f64(400.0 * P + 2.04), r25), next.plus(1));
    }
}
