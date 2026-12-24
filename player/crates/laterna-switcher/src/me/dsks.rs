//! DSKs (downstream keys, "dskN" in routes) lie over the program after the PGM/PVW mix: any scene, keyed by its
//! alpha, each with ON AIR (cut), AUTO (a fade at its own rate) and TIE (on or off with the next take). `DskState`
//! is the layer's state in time; `Dsk` carries it out on the source. A scene can play its own out animation
//! instead of the fade: it sets the number variable `outSeconds`; going off, its `onAir` goes to 0 and the key stays
//! up that long.

use std::sync::Arc;
use std::time::Instant;

use laterna_show_types::ids::SceneId;
use laterna_core::api::command::DskCommand;

use crate::source::SourceThread;
use super::dsk_state::DskState;
use super::me::{runs, Me};
use super::program::Dest;
use super::restart_copy::{RestartCopy, Taken};

/// A DSK: its state and its source.
#[derive(Default)]
pub struct Dsk {
    pub state: DskState,
    pub src: Option<Arc<SourceThread>>,
    /// restart on take: a fresh copy of the source waiting at its first frame (see `Me::arm`)
    pub restart_copy: RestartCopy,
    /// the source's `onAir` variable as last set (1 while on air)
    air_var: bool,
}

impl Dsk {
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
            source.set_var(&"onAir".into(), 0.0);
            self.air_var = false;
        }
    }

    pub fn auto(&mut self, secs: f64) {
        let played = self.state.auto(secs, Instant::now(), self.out_seconds());
        self.went_out(played);
    }

    /// Tied, while the transition bar is moved: as far on or off as the bar mixes. A key that goes off with its out animation stays up
    /// until the take, where that plays.
    fn follow_bar(&mut self, mix: Option<f64>) {
        if self.state.on() && self.out_seconds().is_some() {
            return;
        }
        self.state.follow_bar(mix);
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

    /// Armed while off air: a source that restarts on take starts over now, as its fresh copy, so that preview shows it from its
    /// beginning (a video that played once plays again). Another fresh copy then loads for the take. True: it started over.
    fn start_over(&mut self) -> bool {
        let Some(name) = self.src.as_ref().map(|source| source.name.clone()) else { return false };
        let Taken::Ready(fresh) = self.restart_copy.take(&name) else { return false };
        if fresh.held() {
            fresh.start();
        }
        self.src = Some(fresh);
        self.air_var = false;
        true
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
                source.set_var(&"onAir".into(), 1.0);
            }
            self.air_var = true;
        }
    }
}

impl Me {
    /// A command to DSK `k` (there is one).
    pub(super) fn dsk(&mut self, k: usize, command: DskCommand) {
        match command {
            DskCommand::Arm { scene, armed } => {
                let Some(index) = self.scene(&scene) else { return };
                let name = self.show.scenes[index].id.clone();
                if self.loading_for_dsk(k, &name) || runs(&self.dsks[k].src, &name) {
                    let key = &mut self.dsks[k];
                    if armed && !key.state.tie() && !key.state.shows() && key.start_over() {
                        log::info!("{}: KEY {}: {} starts over in preview", self.name, k + 1, name);
                    }
                    key.state.set_tie(armed);
                } else {
                    // a new copy of the key's crashed scene comes where the old one is: armed or not as before
                    let again = self.dsks[k].src.as_ref().is_some_and(|source| source.name == name);
                    self.load(index, Dest::Dsk(k), false);
                    if !again {
                        self.dsks[k].state.set_tie(armed);
                    }
                }
            }
            DskCommand::Source { scene: id } => {
                let Some(index) = self.scene(&id) else { return };
                let name = self.show.scenes[index].id.clone();
                if !runs(&self.dsks[k].src, &name) && !self.loading_for_dsk(k, &name) {
                    self.load(index, Dest::Dsk(k), false);
                }
            }
            DskCommand::Cut { on_air } if on_air == self.dsks[k].state.on() => {}
            DskCommand::Cut { .. } => {
                self.dsks[k].state.cut();
                self.dsks[k].state.set_tie(false);
                self.start_keys();
                log::info!("{}: KEY {} {}", self.name, k + 1, if self.dsks[k].state.on() { "on air" } else { "off" });
            }
            DskCommand::Auto { on_air } if on_air == self.dsks[k].state.on() => {}
            DskCommand::Auto { .. } => {
                let key = &mut self.dsks[k];
                if !key.state.fading() {
                    let rate = key.state.rate();
                    key.auto(rate.secs());
                    key.state.set_tie(false);
                    self.start_keys();
                    log::info!("{}: KEY {} AUTO {:.2} s ({})", self.name, k + 1, rate.secs(), if self.dsks[k].state.on() { "on" } else { "off" });
                }
            }
            DskCommand::RateUp => {
                let state = &mut self.dsks[k].state;
                state.set_rate(state.rate().longer());
            }
            DskCommand::RateDown => {
                let state = &mut self.dsks[k].state;
                state.set_rate(state.rate().shorter());
            }
        }
    }

    /// The scene `name` is loading for DSK `k`.
    fn loading_for_dsk(&self, k: usize, name: &SceneId) -> bool {
        self.program.loading.iter().any(|(source, dest)| *dest == Dest::Dsk(k) && source.name == *name)
    }

    /// The keys going on air start (see `Dsk::start`).
    pub(super) fn start_keys(&mut self) {
        for key in self.dsks.iter_mut().filter(|key| key.state.on()) {
            key.start();
        }
    }

    /// A DSK is tied to the next take.
    pub(super) fn tied(&self) -> bool {
        self.dsks.iter().any(|key| key.state.tie())
    }

    /// The tied keys as far as the transition bar mixes (None: back where it rests); those coming on air start.
    pub(super) fn keys_follow_bar(&mut self, mix: Option<f64>) {
        for key in self.dsks.iter_mut() {
            key.follow_bar(mix);
        }
        self.start_keys();
    }

    /// A CUT: the tied keys go on or off with it (their tie used up; going off with their out animation if they
    /// have one).
    pub(super) fn cut_tied(&mut self) {
        for key in self.dsks.iter_mut().filter(|key| key.state.tie()) {
            key.take();
            key.state.set_tie(false);
        }
        self.start_keys();
    }

    /// The keys' fades one frame on; those going on air start.
    pub(super) fn step_keys(&mut self) {
        for key in self.dsks.iter_mut() {
            key.step();
        }
        self.start_keys();
    }
}
