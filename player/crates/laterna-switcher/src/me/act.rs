//! What the ME does on a command: cue, take (the swap), keys, FTB, rates; a saved scene reloaded, a value edited.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::{MeCommand, SceneId};

use crate::source::SourceThread;
use super::me::Me;
use super::program::Dest;

impl Me {
    /// The take: PVW becomes PGM (a scene that restarts on take as its fresh copy). A tied key went with it: its
    /// tie is used up.
    pub(super) fn swap(&mut self) {
        self.take_fresh();
        for d in self.keys.iter_mut() {
            d.state.set_tie(false);
        }
        let p = &mut self.program;
        std::mem::swap(&mut p.pgm, &mut p.pvw);
        let stale = std::mem::take(&mut p.pgm_stale);
        p.transition.end_auto();
        let name = |s: &Option<Arc<SourceThread>>| s.as_ref().map_or("black".to_string(), |s| s.name.clone());
        log::info!("{}: on air: {} (preview: {})", self.name, name(&self.program.pgm), name(&self.program.pvw));
        // the scene that went off air runs on, on preview (restart on take: `arm` loads its next fresh copy);
        // saved in the editor while it was on air: loaded again (unless something was cued)
        let name = self.program.pvw.as_ref().map(|s| s.name.clone()).filter(|_| stale);
        if let Some(name) = name {
            if let (Some(i), false) = (self.index_of(&name), self.program.cueing()) {
                log::info!("{}: {}: saved while on air, reloading on preview", self.name, name);
                self.load(i, Dest::Pvw { reloaded: true }, true);
            }
        }
    }

    /// A value edited in the editor, in the copies of `scene` on this ME: preview, the fresh copies waiting for a
    /// take, keys off air; PGM and keys on air only with `on_air`.
    pub(super) fn edit_value(&mut self, scene: &str, param: &str, value: laterna_source::ParamValue, on_air: bool) {
        let mut targets: Vec<&Arc<SourceThread>> = vec![];
        targets.extend(self.program.pvw.iter().chain(self.program.restart_copy.src.iter()));
        if on_air {
            targets.extend(self.program.pgm.iter());
        }
        for d in &self.keys {
            if on_air || !d.state.shows() {
                targets.extend(d.src.iter());
            }
            targets.extend(d.restart_copy.src.iter());
        }
        for s in targets.into_iter().filter(|s| s.name == scene) {
            s.set_param(param, value.clone());
        }
    }

    /// A scene saved in the editor: reloaded where it is on preview (and on air when `pgm_too`).
    pub(super) fn reload_saved(&mut self, id: &str) {
        let (name, pgm_too) = match id.strip_prefix("pgm:") {
            Some(n) => (n, true),
            None => (id, false),
        };
        if self.index_of(name).is_none() && self.show.catalog.rescan().is_ok() {
            self.scenes = self.show.catalog.scenes();
        }
        let Some(i) = self.index_of(name) else { return };
        for k in 0..self.keys.len() {
            if self.keys[k].src.as_ref().is_some_and(|s| s.name == name) {
                log::info!("{}: saved {}: reloading on KEY {}", self.name, name, k + 1);
                self.load(i, Dest::KeyLayer(k), false);
            }
        }
        let auto = self.program.transition.auto.is_some();
        let on_pvw = self.program.pvw.as_ref().is_some_and(|s| s.name == name);
        let on_pgm = self.program.pgm.as_ref().is_some_and(|s| s.name == name);
        if on_pgm && (!pgm_too || auto) {
            self.program.pgm_stale = true;
            log::info!("{}: saved {} (on air: not reloaded now, but when it goes back to preview)", self.name, name);
        } else if on_pgm {
            log::info!("{}: saved {}: reloading on air", self.name, name);
            self.load(i, Dest::Pgm, false);
        }
        if on_pvw && !auto {
            log::info!("{}: saved {}: reloading on preview", self.name, name);
            self.load(i, Dest::Pvw { reloaded: true }, false);
        } else if !on_pgm && !self.keys.iter().any(|d| d.src.as_ref().is_some_and(|s| s.name == name)) {
            log::info!("{}: saved {}", self.name, name);
        }
    }

    /// The catalog index of the scene `id`; one that is not in the catalog (gone with a rescan) is said.
    pub(super) fn scene(&self, id: &SceneId) -> Option<usize> {
        let i = self.index_of(id.as_str());
        if i.is_none() {
            log::warn!("{}: {}: no such scene (rescanned?)", self.name, id.as_str());
        }
        i
    }

    /// An operator's command.
    pub(super) fn act(&mut self, c: MeCommand) {
        match c {
            MeCommand::Cue(id) => {
                if let Some(i) = self.scene(&id) {
                    self.cue(i);
                }
            }
            MeCommand::Program(id) => {
                if let Some(i) = self.scene(&id) {
                    self.program(i);
                }
            }
            MeCommand::Cut => {
                if self.program.transition.auto.is_some() {
                    // the running AUTO ends at once (its tied keys too)
                    log::info!("{}: CUT", self.name);
                    for d in self.keys.iter_mut().filter(|d| d.state.tie()) {
                        d.state.finish_fade();
                    }
                    self.swap();
                } else if self.program.pvw.is_some() || self.tied() {
                    log::info!("{}: CUT", self.name);
                    self.cut_tied();
                    if self.program.pvw.is_some() {
                        self.swap();
                    }
                }
            }
            MeCommand::Auto => {
                if self.program.transition.auto.is_none() && (self.program.pvw.is_some() || self.tied()) {
                    let rate = self.program.transition.rate;
                    if rate <= 0.0 {
                        self.cut_tied();
                        if self.program.pvw.is_some() {
                            self.swap();
                        }
                    } else {
                        log::info!("{}: AUTO {:.2} s", self.name, rate);
                        for d in self.keys.iter_mut().filter(|d| d.state.tie()) {
                            d.auto(rate);
                        }
                        self.start_keys();
                        if self.program.pvw.is_some() {
                            self.take_fresh();
                            self.program.transition.start_auto(Instant::now());
                        } else {
                            // only keys: their tie is used up now (with a PVW take: when it ends)
                            self.keys.iter_mut().for_each(|d| d.state.set_tie(false));
                        }
                    }
                }
            }
            MeCommand::Key(k, _) if k >= self.keys.len() => {}
            MeCommand::Key(k, c) => self.key(k, c),
            MeCommand::Brightness(b) => self.brightness = (b as f64).clamp(0.0, 1.0),
            MeCommand::Ftb => {
                self.program.transition.toggle_ftb();
                log::info!("{}: {}", self.name, if self.program.transition.ftb_on() { "FTB: to black" } else { "FTB: back" });
            }
            MeCommand::RateUp => self.program.transition.rate_by(0.25),
            MeCommand::RateDown => self.program.transition.rate_by(-0.25),
            MeCommand::Automix(every) => self.set_automix(every),
        }
    }
}
