//! AUTO and FTB as on an ATEM: AUTO dissolves PVW over PGM at the rate and then the two swap, FTB fades the program
//! (and its keys) to black.

use std::time::Instant;

use laterna_core::show::settings::TransitionRate;

/// AUTO and FTB: when the AUTO began, its rate, and how far the program has faded to black.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub(super) auto: Option<Instant>,
    /// how long AUTO and FTB take
    pub(super) rate: TransitionRate,
    /// how long this AUTO takes, if not that (it goes together with another ME's)
    pub(super) auto_rate: Option<TransitionRate>,
    /// FTB is on (the fade goes to black), or off (back)
    pub(super) ftb_on: bool,
    /// 0: none, 1: black
    pub(super) ftb: f64,
}

impl Transition {
    /// No AUTO, no FTB; AUTO and FTB take `rate`.
    pub fn new(rate: TransitionRate) -> Transition {
        Transition { auto: None, rate, auto_rate: None, ftb_on: false, ftb: 0.0 }
    }

    /// An AUTO is running.
    pub fn running(&self) -> bool {
        self.auto.is_some()
    }

    /// How long AUTO and FTB take.
    pub fn rate(&self) -> TransitionRate {
        self.rate
    }

    /// How far the program has faded to black: 0 none, 1 black.
    pub fn ftb(&self) -> f64 {
        self.ftb
    }

    /// FTB is on (the fade goes to black), or off (back).
    pub fn ftb_on(&self) -> bool {
        self.ftb_on
    }

    /// An AUTO begins at `now`, at `rate` instead of the ME's own.
    pub fn start_auto(&mut self, now: Instant, rate: Option<TransitionRate>) {
        self.auto = Some(now);
        self.auto_rate = rate;
    }

    /// The AUTO is over (the take).
    pub fn end_auto(&mut self) {
        self.auto = None;
    }

    /// FTB on (to black), or off again.
    pub fn set_ftb(&mut self, on: bool) {
        self.ftb_on = on;
    }

    /// Another rate from now on.
    pub fn set_rate(&mut self, rate: TransitionRate) {
        self.rate = rate;
    }

    /// AUTO's mix at `now` (0..1), None without one.
    pub fn mix(&self, now: Instant) -> Option<f64> {
        self.progress(now).map(|progress| progress.min(1.0))
    }

    /// How far the AUTO is at `now`, over 1 once it is over.
    fn progress(&self, now: Instant) -> Option<f64> {
        let secs = self.auto_rate.unwrap_or(self.rate).secs().max(1e-6);
        self.auto.map(|began| now.duration_since(began).as_secs_f64() / secs)
    }

    /// One frame on (`dt` seconds since the last): FTB a step further. The mix of PVW over PGM for this frame, and
    /// whether the AUTO is over (then the take is due and the mix is 0 again).
    pub fn step(&mut self, now: Instant, dt: f64) -> (f64, bool) {
        let step = if self.rate.0.is_zero() { 1.0 } else { dt / self.rate.secs() };
        self.ftb = if self.ftb_on { (self.ftb + step).min(1.0) } else { (self.ftb - step).max(0.0) };
        match self.progress(now) {
            Some(m) if m >= 1.0 => (0.0, true),
            Some(m) => (m, false),
            None => (0.0, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn auto_mixes_then_takes() {
        let t0 = Instant::now();
        let mut t = Transition { auto: Some(t0), rate: TransitionRate::from_secs(2.0), auto_rate: None, ftb_on: false, ftb: 0.0 };
        assert_eq!(t.step(t0 + Duration::from_millis(500), 0.02), (0.25, false));
        assert_eq!(t.mix(t0 + Duration::from_secs(1)), Some(0.5));
        assert_eq!(t.step(t0 + Duration::from_secs(2), 0.02), (0.0, true), "over: the take");
        let linked = Transition { auto_rate: Some(TransitionRate::from_secs(1.0)), ..t.clone() };
        assert_eq!(linked.mix(t0 + Duration::from_millis(500)), Some(0.5), "at another ME's rate");
        assert_eq!(Transition { auto: None, ..t }.step(t0, 0.02), (0.0, false));
    }

    #[test]
    fn ftb_fades_at_the_rate() {
        let now = Instant::now();
        let mut t = Transition { auto: None, rate: TransitionRate::from_secs(1.0), auto_rate: None, ftb_on: true, ftb: 0.0 };
        for _ in 0..5 {
            t.step(now, 0.1);
        }
        assert!((t.ftb - 0.5).abs() < 1e-9);
        t.ftb_on = false;
        t.step(now, 1.0);
        assert_eq!(t.ftb, 0.0, "back, not below");
        t.rate = TransitionRate::from_secs(0.0);
        t.ftb_on = true;
        t.step(now, 0.01);
        assert_eq!(t.ftb, 1.0, "rate 0: at once");
    }
}
