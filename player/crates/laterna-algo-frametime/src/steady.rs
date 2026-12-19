//! Animation time that advances evenly. A frame's moment on screen is a whole number of frame periods after the one
//! before it, but the moment its thread gets to render wanders by milliseconds; a patch that reads the wall clock
//! there moves in uneven steps (judder) although no frame is dropped. `Steady` turns "now" at each frame into a time
//! that advances by exactly one period per frame and still stays with the wall clock:
//!   - a single late frame changes nothing (the outputs' queues even it out);
//!   - a small lasting offset (a frame lost, a display or card clock a little off) is made up by running a few per
//!     cent faster or slower for a moment, which nobody sees;
//!   - frames that stay late (an overloaded machine) or a long stall: the time follows in whole periods.
//!
//! It never goes back (a video would seek).

/// Correction per frame: this share of the offset (phase), and of it into the period (a rate that is off).
const PHASE: f64 = 0.05;
const RATE: f64 = 0.002;
/// Frames in a row that must be more than half a period off before the time is corrected.
const PATIENCE: u32 = 10;

#[derive(Default)]
pub struct Steady {
    /// the time is `anchor + n * nominal`: whole periods, without adding up rounding errors (a video frame's start
    /// is compared with it)
    anchor: f64,
    n: u64,
    nominal: f64,
    /// while correcting: the period measured so far
    period: Option<f64>,
    /// frames in a row that were off
    off: u32,
    /// frames in a row that came late
    late: u32,
    /// the last frame's "now"; None before the first
    wall: Option<f64>,
}

impl Steady {
    /// The time now.
    pub fn time(&self) -> f64 {
        self.anchor + self.n as f64 * self.nominal
    }

    fn set(&mut self, t: f64) {
        self.anchor = t;
        self.n = 0;
    }

    /// The next frame's time. `wall`: now (seconds), `nominal`: the frame period it is meant to have.
    pub fn advance(&mut self, wall: f64, nominal: f64) -> f64 {
        let prev = self.time();
        let Some(last) = self.wall.replace(wall) else {
            self.nominal = nominal;
            self.set(wall);
            return wall;
        };
        if (nominal - self.nominal).abs() > 1e-9 {
            // another frame rate
            self.set(prev);
            self.nominal = nominal;
            self.period = None;
        }
        self.late = if wall - last > 1.5 * nominal { self.late + 1 } else { 0 };
        // how far the wall clock is ahead of the next regular time
        let ahead = wall - (prev + nominal);
        if ahead > 0.5 * nominal && (self.late >= 2 || ahead > 5.0 * nominal) {
            self.n += ((wall - prev) / nominal).round().max(1.0) as u64;
            self.period = None;
            self.off = 0;
            return self.time();
        }
        self.off = if ahead.abs() > 0.5 * nominal { self.off + 1 } else { 0 };
        if self.period.is_none() && self.off >= PATIENCE {
            self.period = Some(nominal);
        }
        let Some(p) = self.period else {
            self.n += 1;
            return self.time();
        };
        let p = (p + RATE * ahead).clamp(0.5 * nominal, 2.0 * nominal);
        // (far ahead of the wall clock: wait for it)
        let step = if ahead < -3.0 * nominal { 0.0 } else { (p + PHASE * ahead).max(0.0) };
        self.set(prev + step);
        let done = ahead.abs() < 0.05 * nominal && (p - nominal).abs() < 0.002 * nominal;
        self.period = (!done).then_some(p);
        self.time()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: f64 = 0.02;

    /// Feeds frames at these moments; their times.
    fn run(s: &mut Steady, walls: impl Iterator<Item = f64>, nominal: f64) -> Vec<f64> {
        walls.map(|w| s.advance(w, nominal)).collect()
    }
    fn steps(t: &[f64]) -> Vec<f64> {
        t.windows(2).map(|w| w[1] - w[0]).collect()
    }
    /// a repeatable jitter of ± `by`
    fn jitter(k: usize, by: f64) -> f64 {
        ((k as f64 * 12.9898).sin() * 43758.5453).fract() * by
    }

    #[test]
    fn jitter_and_single_late_frames_do_not_show() {
        let mut s = Steady::default();
        // ± 6 ms, and every 100th frame 25 ms late (the next ones catch up)
        let t = run(&mut s, (0..5000).map(|k| 100.0 + k as f64 * P + jitter(k, 0.006) + if k % 100 == 99 { 0.025 } else { 0.0 }), P);
        assert!(steps(&t).iter().all(|d| (d - P).abs() < 1e-9), "every step one period");
        // whole periods since the start, also much later: a video picks its frames without a doubt
        let off = (t[4999] - t[0]) / P;
        assert!((off - off.round()).abs() < 1e-6);
    }

    #[test]
    fn a_clock_a_little_off_is_followed() {
        // a card 100 ppm fast, a display at 59.94 instead of 60, for ten minutes
        for (real, nominal) in [(0.02 * 0.9999, 0.02), (1.0 / 59.94, 1.0 / 60.0)] {
            let mut s = Steady::default();
            let n = 30_000;
            let t = run(&mut s, (0..n).map(|k| k as f64 * real + jitter(k, 0.001)), nominal);
            let worst = t.iter().enumerate().map(|(k, t)| (t - k as f64 * real).abs()).fold(0.0, f64::max);
            assert!(worst < 0.8 * nominal, "{}: never further off than {}", nominal, worst);
            assert!(steps(&t).iter().all(|d| (d - nominal).abs() < 0.1 * nominal), "no visible step");
        }
    }

    #[test]
    fn a_lost_frame_is_made_up_gently() {
        let mut s = Steady::default();
        let t = run(&mut s, (0..1000).map(|k| k as f64 * P + if k > 300 { P } else { 0.0 } + jitter(k, 0.002)), P);
        assert!(steps(&t).iter().all(|d| (d - P).abs() < 0.1 * P), "no jump");
        assert!((t[999] - (999.0 * P + P)).abs() < 0.5 * P, "made up");
    }

    #[test]
    fn another_rate_than_meant_settles() {
        // a 60 Hz display where 50 was meant, 50 where 60 was meant
        for (real, nominal) in [(1.0 / 60.0, 0.02), (0.02, 1.0 / 60.0)] {
            let mut s = Steady::default();
            let t = run(&mut s, (0..3000).map(|k| k as f64 * real), nominal);
            let d = steps(&t);
            assert!(d.iter().all(|d| *d >= 0.0), "never back");
            assert!(d[1000..].iter().all(|d| (d - real).abs() < 0.03 * real), "even steps at the real rate");
            assert!(t.iter().enumerate().all(|(k, t)| (t - k as f64 * real).abs() < 0.15), "with the wall clock");
        }
    }

    #[test]
    fn overload_and_stalls_follow_the_wall_clock() {
        // 25, 12 and 7 frames a second where 50 were meant: no slow motion
        for real in [0.04, 0.083, 0.143] {
            let mut s = Steady::default();
            let t = run(&mut s, (0..200).map(|k| k as f64 * real), P);
            assert!(t.iter().enumerate().all(|(k, t)| (t - k as f64 * real).abs() < 0.05 + P), "{}", real);
        }
        // a stall of two seconds: caught up at once, then even again
        let mut s = Steady::default();
        let t = run(&mut s, (0..400).map(|k| k as f64 * P + if k >= 200 { 2.0 } else { 0.0 }), P);
        assert!((t[200] - (200.0 * P + 2.0)).abs() < P);
        assert!(steps(&t[200..]).iter().all(|d| (d - P).abs() < 1e-9));
        // another frame rate on the way
        let last = s.time();
        assert!((s.advance(400.0 * P + 2.0, 0.04) - last - 0.04).abs() < 1e-9);
    }
}
