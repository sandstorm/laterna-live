//! Key layers (downstream keys, "keyN" in routes; the ME's "keys", default 2) lie over the program, after the
//! PGM/PVW mix: any scene of the show, keyed by its alpha (premultiplied), each with ON AIR (cut), AUTO (a fade
//! at its own rate) and TIE (it goes on or off with the next CUT / AUTO). FTB fades them too. The preview shows the
//! keys that will be on after the next take.
//!
//! A scene can play its own out animation instead of the fade: it sets the number variable `outSeconds`; going off,
//! its variable `onAir` goes to 0 and the key stays up that long. `KeyState` is the layer's state and its steps in
//! time (no source); `KeyLayer` carries them out on the source.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::KeyCommand;

use crate::source::SourceThread;
use super::program::Dest;
use super::restart_copy::{RestartCopy, Taken};
use super::me::{runs, Me};

/// A key layer's state.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyState {
    /// on air, or the state a running fade ends in
    on: bool,
    level: f64,
    /// (start, from, to, seconds)
    fade: Option<(Instant, f64, f64, f64)>,
    tie: bool,
    /// its AUTO's seconds
    rate: f64,
    /// going off with the scene's own out animation: (start, its outSeconds); the key stays up until it ends
    out: Option<(Instant, f64)>,
    /// it has been on air since its source came: once off again and not armed, the source is let go
    aired: bool,
}

impl Default for KeyState {
    fn default() -> KeyState {
        KeyState { on: false, level: 0.0, fade: None, tie: false, rate: 1.0, out: None, aired: false }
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

    /// Its AUTO's seconds.
    pub fn rate(&self) -> f64 {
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

    /// The AUTO's rate `by` seconds longer (up to 10 s), or shorter (negative, down to 0).
    pub fn rate_by(&mut self, by: f64) {
        self.rate = if by > 0.0 { (self.rate + by).min(10.0) } else { (self.rate + by).max(0.0) };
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
        if let Some((t, secs)) = self.out {
            if now.duration_since(t).as_secs_f64() >= secs {
                self.out = None;
                self.level = 0.0;
            }
        }
        if let Some((t, from, to, secs)) = self.fade {
            let p = now.duration_since(t).as_secs_f64() / secs;
            if p >= 1.0 {
                self.level = to;
                self.fade = None;
            } else {
                self.level = from + (to - from) * p;
            }
        }
        let gone = self.aired && !self.on && self.level <= 0.0 && self.fade.is_none() && self.out.is_none() && !self.tie;
        if gone {
            self.aired = false;
        }
        gone
    }
}

/// A key layer: its state and its source.
#[derive(Default)]
pub struct KeyLayer {
    pub state: KeyState,
    pub src: Option<Arc<SourceThread>>,
    /// restart on take: a fresh copy of the source waiting at its first frame (see `Me::arm`)
    pub restart_copy: RestartCopy,
    /// the source's `onAir` variable as last set (1 while on air)
    air_var: bool,
}

impl KeyLayer {
    pub fn set_source(&mut self, s: Arc<SourceThread>) {
        self.src = Some(s);
        self.air_var = false;
    }

    /// How long the source's out animation takes, if it has one.
    fn out_seconds(&self) -> Option<f64> {
        self.src.as_ref().and_then(|s| s.out_seconds())
    }

    /// The source plays its out animation: `onAir` 0.
    fn went_out(&mut self, played: bool) {
        if let Some(s) = self.src.as_ref().filter(|_| played) {
            s.set_var("onAir", 0.0);
            self.air_var = false;
        }
    }

    pub fn auto(&mut self, secs: f64) {
        let played = self.state.auto(secs, Instant::now(), self.out_seconds());
        self.went_out(played);
    }

    fn take(&mut self) {
        let played = self.state.take(Instant::now(), self.out_seconds());
        self.went_out(played);
    }

    pub fn step(&mut self) {
        if self.state.step(Instant::now()) {
            self.src = None;
            self.restart_copy.clear();
        }
    }

    /// Going on air: a source that restarts on take as its fresh copy, starting now, its `onAir` 1.
    fn start(&mut self) {
        if let Some(name) = self.src.as_ref().map(|s| s.name.clone()) {
            if let Taken::Ready(f) = self.restart_copy.take(&name) {
                self.src = Some(f);
            }
        }
        self.restart_copy.clear();
        if let Some(s) = self.src.as_ref().filter(|s| s.held()) {
            s.start();
        }
        // `onAir` back to 1 (it was 0 after an out animation; a fresh copy has the scene's own value)
        if !self.air_var {
            if let Some(s) = self.src.as_ref() {
                s.set_var("onAir", 1.0);
            }
            self.air_var = true;
        }
    }
}

impl Me {
    /// A command to key layer `k` (there is one).
    pub(super) fn key(&mut self, k: usize, c: KeyCommand) {
        match c {
            KeyCommand::Arm(id) => {
                let Some(i) = self.scene(&id) else { return };
                // the key's source: armed for the next take (tapped again: disarmed)
                let name = self.scenes[i].id.clone();
                let loading = self.program.loading.iter().any(|(s, d)| *d == Dest::KeyLayer(k) && s.name == name);
                if loading || runs(&self.keys[k].src, &name) {
                    self.keys[k].state.toggle_tie();
                } else {
                    // a new copy of the key's crashed scene comes where the old one is: armed or not as before
                    let again = self.keys[k].src.as_ref().is_some_and(|s| s.name == name);
                    self.load(i, Dest::KeyLayer(k), false);
                    if !again {
                        self.keys[k].state.set_tie(true);
                    }
                }
            }
            KeyCommand::Source(id) => {
                let Some(i) = self.scene(&id) else { return };
                let name = &self.scenes[i].id;
                let same = runs(&self.keys[k].src, name);
                if !same && !self.program.loading.iter().any(|(s, d)| *d == Dest::KeyLayer(k) && &s.name == name) {
                    self.load(i, Dest::KeyLayer(k), false);
                }
            }
            KeyCommand::Cut => {
                self.keys[k].state.cut();
                self.keys[k].state.set_tie(false);
                self.start_keys();
                log::info!("{}: KEY {} {}", self.name, k + 1, if self.keys[k].state.on() { "on air" } else { "off" });
            }
            KeyCommand::Auto => {
                let d = &mut self.keys[k];
                if !d.state.fading() {
                    let rate = d.state.rate();
                    d.auto(rate);
                    d.state.set_tie(false);
                    self.start_keys();
                    log::info!("{}: KEY {} AUTO {:.2} s ({})", self.name, k + 1, rate, if self.keys[k].state.on() { "on" } else { "off" });
                }
            }
            KeyCommand::Tie => self.keys[k].state.toggle_tie(),
            KeyCommand::RateUp => self.keys[k].state.rate_by(0.25),
            KeyCommand::RateDown => self.keys[k].state.rate_by(-0.25),
        }
    }

    /// The keys going on air start (see `KeyLayer::start`).
    pub(super) fn start_keys(&mut self) {
        for d in self.keys.iter_mut().filter(|d| d.state.on()) {
            d.start();
        }
    }

    /// A key layer is tied to the next take.
    pub(super) fn tied(&self) -> bool {
        self.keys.iter().any(|d| d.state.tie())
    }

    /// A CUT: the tied keys go on or off with it (their tie used up; going off with their out animation if they
    /// have one).
    pub(super) fn cut_tied(&mut self) {
        for d in self.keys.iter_mut().filter(|d| d.state.tie()) {
            d.take();
            d.state.set_tie(false);
        }
        self.start_keys();
    }

    /// The keys' fades one frame on; those going on air start.
    pub(super) fn step_keys(&mut self) {
        for d in self.keys.iter_mut() {
            d.step();
        }
        self.start_keys();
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
