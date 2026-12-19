//! Key layers (downstream keys, "keyN" in routes) lie over the program after the PGM/PVW mix: any scene, keyed by its
//! alpha, each with ON AIR (cut), AUTO (a fade at its own rate) and TIE (on or off with the next take). `KeyState`
//! is the layer's state in time; `KeyLayer` carries it out on the source. A scene can play its own out animation
//! instead of the fade: it sets the number variable `outSeconds`; going off, its `onAir` goes to 0 and the key stays
//! up that long.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::KeyCommand;

use crate::source::SourceThread;
use super::key_state::KeyState;
use super::me::{runs, Me};
use super::program::Dest;
use super::restart_copy::{RestartCopy, Taken};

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
    pub fn set_source(&mut self, source: Arc<SourceThread>) {
        self.src = Some(source);
        self.air_var = false;
    }

    /// How long the source's out animation takes, if it has one.
    fn out_seconds(&self) -> Option<f64> {
        self.src.as_ref().and_then(|source| source.out_seconds())
    }

    /// The source plays its out animation: `onAir` 0.
    fn went_out(&mut self, played: bool) {
        if let Some(source) = self.src.as_ref().filter(|_| played) {
            source.set_var("onAir", 0.0);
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
        if let Some(name) = self.src.as_ref().map(|source| source.name.clone()) {
            if let Taken::Ready(fresh) = self.restart_copy.take(&name) {
                self.src = Some(fresh);
            }
        }
        self.restart_copy.clear();
        if let Some(source) = self.src.as_ref().filter(|source| source.held()) {
            source.start();
        }
        // `onAir` back to 1 (it was 0 after an out animation; a fresh copy has the scene's own value)
        if !self.air_var {
            if let Some(source) = self.src.as_ref() {
                source.set_var("onAir", 1.0);
            }
            self.air_var = true;
        }
    }
}

impl Me {
    /// A command to key layer `k` (there is one).
    pub(super) fn key(&mut self, k: usize, command: KeyCommand) {
        match command {
            KeyCommand::Arm(id) => {
                let Some(index) = self.scene(&id) else { return };
                // the key's source: armed for the next take (tapped again: disarmed)
                let name = self.scenes[index].id.clone();
                if self.loading_for_key(k, &name) || runs(&self.keys[k].src, &name) {
                    self.keys[k].state.toggle_tie();
                } else {
                    // a new copy of the key's crashed scene comes where the old one is: armed or not as before
                    let again = self.keys[k].src.as_ref().is_some_and(|source| source.name == name);
                    self.load(index, Dest::KeyLayer(k), false);
                    if !again {
                        self.keys[k].state.set_tie(true);
                    }
                }
            }
            KeyCommand::Source(id) => {
                let Some(index) = self.scene(&id) else { return };
                let name = self.scenes[index].id.clone();
                if !runs(&self.keys[k].src, &name) && !self.loading_for_key(k, &name) {
                    self.load(index, Dest::KeyLayer(k), false);
                }
            }
            KeyCommand::Cut => {
                self.keys[k].state.cut();
                self.keys[k].state.set_tie(false);
                self.start_keys();
                log::info!("{}: KEY {} {}", self.name, k + 1, if self.keys[k].state.on() { "on air" } else { "off" });
            }
            KeyCommand::Auto => {
                let key = &mut self.keys[k];
                if !key.state.fading() {
                    let rate = key.state.rate();
                    key.auto(rate.secs());
                    key.state.set_tie(false);
                    self.start_keys();
                    log::info!("{}: KEY {} AUTO {:.2} s ({})", self.name, k + 1, rate.secs(), if self.keys[k].state.on() { "on" } else { "off" });
                }
            }
            KeyCommand::RateUp => {
                let state = &mut self.keys[k].state;
                state.set_rate(state.rate().longer());
            }
            KeyCommand::RateDown => {
                let state = &mut self.keys[k].state;
                state.set_rate(state.rate().shorter());
            }
        }
    }

    /// The scene `name` is loading for key layer `k`.
    fn loading_for_key(&self, k: usize, name: &str) -> bool {
        self.program.loading.iter().any(|(source, dest)| *dest == Dest::KeyLayer(k) && source.name == name)
    }

    /// The keys going on air start (see `KeyLayer::start`).
    pub(super) fn start_keys(&mut self) {
        for key in self.keys.iter_mut().filter(|key| key.state.on()) {
            key.start();
        }
    }

    /// A key layer is tied to the next take.
    pub(super) fn tied(&self) -> bool {
        self.keys.iter().any(|key| key.state.tie())
    }

    /// A CUT: the tied keys go on or off with it (their tie used up; going off with their out animation if they
    /// have one).
    pub(super) fn cut_tied(&mut self) {
        for key in self.keys.iter_mut().filter(|key| key.state.tie()) {
            key.take();
            key.state.set_tie(false);
        }
        self.start_keys();
    }

    /// The keys' fades one frame on; those going on air start.
    pub(super) fn step_keys(&mut self) {
        for key in self.keys.iter_mut() {
            key.step();
        }
        self.start_keys();
    }
}
