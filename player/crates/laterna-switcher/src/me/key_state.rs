//! `KeyState`: a key layer's state and its steps in time (cut, fade, tie, an out animation), without a source.

use std::time::Instant;

use laterna_core::show::settings::TransitionRate;

/// A key layer's state.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyState {
    /// on air, or the state a running fade ends in
    on: bool,
    level: f64,
    /// (start, from, to, seconds)
    fade: Option<(Instant, f64, f64, f64)>,
    tie: bool,
    /// how long its AUTO takes
    rate: TransitionRate,
    /// going off with the scene's own out animation: (start, its outSeconds); the key stays up until it ends
    out: Option<(Instant, f64)>,
    /// it has been on air since its source came: once off again and not armed, the source is let go
    aired: bool,
}

impl Default for KeyState {
    fn default() -> KeyState {
        KeyState { on: false, level: 0.0, fade: None, tie: false, rate: TransitionRate::default(), out: None, aired: false }
    }
}

impl KeyState {
    /// On air, or the state a running fade ends in.
    pub fn on(&self) -> bool {
        self.on
    }

    /// 0..1
    pub fn level(&self) -> f64 {
        self.level
    }

    /// Tied to the next take (armed).
    pub fn tie(&self) -> bool {
        self.tie
    }

    /// How long its AUTO takes.
    pub fn rate(&self) -> TransitionRate {
        self.rate
    }

    /// A fade is running.
    pub fn fading(&self) -> bool {
        self.fade.is_some()
    }

    /// It goes off with the scene's own out animation, which is still running.
    #[cfg(test)]
    pub fn playing_out(&self) -> bool {
        self.out.is_some()
    }

    /// On air or fading.
    pub fn shows(&self) -> bool {
        self.on || self.level > 0.0
    }

    /// Tied to the next take, or not.
    pub fn set_tie(&mut self, on: bool) {
        self.tie = on;
    }

    pub fn toggle_tie(&mut self) {
        self.tie = !self.tie;
    }

    /// Another rate for its AUTO from now on.
    pub fn set_rate(&mut self, rate: TransitionRate) {
        self.rate = rate;
    }

    /// On / off at once (no out animation: a hard cut).
    pub fn cut(&mut self) {
        self.fade = None;
        self.out = None;
        self.on = !self.on;
        self.level = if self.on { 1.0 } else { 0.0 };
    }

    /// On / off over `secs`, from `now`. Going off with an out animation of `out` seconds (the source's), that plays
    /// instead of the fade; true then (the source is told).
    pub fn auto(&mut self, secs: f64, now: Instant, out: Option<f64>) -> bool {
        if self.play_out(now, out) {
            return true;
        }
        if secs <= 0.0 {
            self.cut();
            return false;
        }
        self.out = None;
        self.on = !self.on;
        self.fade = Some((now, self.level, if self.on { 1.0 } else { 0.0 }, secs));
        false
    }

    /// A take with the key tied: a cut, or its out animation when it goes off (true).
    pub fn take(&mut self, now: Instant, out: Option<f64>) -> bool {
        let played = self.play_out(now, out);
        if !played {
            self.cut();
        }
        played
    }

    /// Off with the out animation of `out` seconds, if it is on air and has one.
    fn play_out(&mut self, now: Instant, out: Option<f64>) -> bool {
        let Some(secs) = out.filter(|_| self.on) else { return false };
        self.on = false;
        self.fade = None;
        self.level = 1.0;
        self.out = Some((now, secs));
        true
    }

    /// A running fade ends now, where it was going (a CUT during AUTO).
    pub fn finish_fade(&mut self) {
        self.fade = None;
        self.level = if self.on { 1.0 } else { 0.0 };
    }

    /// The state at `now`. True: off air again and not armed, the source can go (it would otherwise keep
    /// rendering, unseen).
    pub fn step(&mut self, now: Instant) -> bool {
        if self.on || self.level > 0.0 {
            self.aired = true;
        }
        if let Some((started, secs)) = self.out {
            if now.duration_since(started).as_secs_f64() >= secs {
                self.out = None;
                self.level = 0.0;
            }
        }
        if let Some((started, from, to, secs)) = self.fade {
            let progress = now.duration_since(started).as_secs_f64() / secs;
            if progress >= 1.0 {
                self.level = to;
                self.fade = None;
            } else {
                self.level = from + (to - from) * progress;
            }
        }
        let gone = self.aired && !self.on && self.level <= 0.0 && self.fade.is_none() && self.out.is_none() && !self.tie;
        if gone {
            self.aired = false;
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn on() -> KeyState {
        KeyState { on: true, level: 1.0, ..Default::default() }
    }

    #[test]
    fn without_an_out_animation_it_fades() {
        let t0 = Instant::now();
        let mut k = on();
        assert!(!k.auto(0.5, t0, None));
        assert!(!k.on && k.fade.is_some() && k.out.is_none());
        assert!(!k.step(t0 + Duration::from_millis(250)));
        assert!((k.level - 0.5).abs() < 1e-9);
        assert!(k.step(t0 + Duration::from_millis(500)), "off air: its source can go");
        assert_eq!((k.level, k.fade), (0.0, None));
    }

    #[test]
    fn with_an_out_animation_it_stays_up_that_long() {
        let t0 = Instant::now();
        let mut k = on();
        assert!(k.auto(0.5, t0, Some(0.2)), "the out animation plays");
        assert!(!k.on && k.fade.is_none() && k.out.is_some());
        assert!(!k.step(t0 + Duration::from_millis(100)));
        assert_eq!(k.level, 1.0, "up while the scene animates out");
        assert!(k.step(t0 + Duration::from_millis(250)));
        assert_eq!(k.level, 0.0);
        // a tied take too; going on air it is a cut
        let mut k = on();
        assert!(k.take(t0, Some(0.2)));
        let mut k = KeyState::default();
        assert!(!k.take(t0, Some(0.2)) && k.on && k.level == 1.0);
    }

    #[test]
    fn armed_or_never_on_air_it_keeps_its_source() {
        let now = Instant::now();
        let mut armed = KeyState { tie: true, aired: true, ..Default::default() };
        assert!(!armed.step(now), "armed: kept");
        assert!(!KeyState::default().step(now), "not on air yet: kept");
        let mut k = on();
        assert!(!k.step(now));
        k.cut();
        assert!(k.step(now), "cut off: its source goes");
    }
}
