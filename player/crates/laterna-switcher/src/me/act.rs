//! What the ME does on a command: cue, take (the swap), keys, FTB, rates; a saved scene reloaded, a value edited.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::show::ids::ControlName;
use laterna_core::api::command::MeCommand;
use laterna_core::show::ids::SceneId;
use laterna_core::show::settings::{EditorReload, TransitionRate};
use laterna_core::show::transition_bar::BarPosition;

use crate::source::SourceThread;
use super::me::Me;
use super::program::Dest;

impl Me {
    /// The take: PVW becomes PGM (a scene that restarts on take as its fresh copy). A tied key went with it: its
    /// tie is used up.
    pub(super) fn swap(&mut self) {
        self.take_fresh();
        for key in self.dsks.iter_mut() {
            key.state.set_tie(false);
        }
        let program = &mut self.program;
        std::mem::swap(&mut program.pgm, &mut program.pvw);
        let stale = std::mem::take(&mut program.pgm_stale);
        program.transition.end_auto();
        let name = |source: &Option<Arc<SourceThread>>| source.as_ref().map_or("black".to_string(), |source| source.name.to_string());
        log::info!("{}: on air: {} (preview: {})", self.name, name(&self.program.pgm), name(&self.program.pvw));
        // the scene that went off air runs on, on preview (restart on take: `arm` loads its next fresh copy);
        // saved in the editor while it was on air: loaded again (unless something was cued)
        let saved_while_on_air = self.program.pvw.as_ref().map(|source| source.name.clone()).filter(|_| stale);
        if let Some(name) = saved_while_on_air {
            if let (Some(index), false) = (self.index_of(&name), self.program.cueing()) {
                log::info!("{}: {}: saved while on air, reloading on preview", self.name, name);
                self.load(index, Dest::Pvw { reloaded: true }, true);
            }
        }
    }

    /// A value edited in the editor, in the copies of `scene` on this ME: preview, the fresh copies waiting for a
    /// take, keys off air; PGM and keys on air only with `EditorReload::AlsoProgram`.
    pub(super) fn edit_value(&mut self, scene: &SceneId, param: &ControlName, value: laterna_source::ParamValue, reload: EditorReload) {
        let on_air = reload == EditorReload::AlsoProgram;
        let mut targets: Vec<&Arc<SourceThread>> = vec![];
        targets.extend(self.program.pvw.iter().chain(self.program.restart_copy.src.iter()));
        if on_air {
            targets.extend(self.program.pgm.iter());
        }
        for key in &self.dsks {
            if on_air || !key.state.shows() {
                targets.extend(key.src.iter());
            }
            targets.extend(key.restart_copy.src.iter());
        }
        for source in targets.into_iter().filter(|source| source.name == *scene) {
            source.set_param(param, value.clone());
        }
    }

    /// A scene saved in the editor: reloaded where it is on preview (and on program with `EditorReload::AlsoProgram`).
    pub(super) fn reload_saved(&mut self, name: &SceneId, reload: EditorReload) {
        let pgm_too = reload == EditorReload::AlsoProgram;
        if self.index_of(name).is_none() && self.show.parts.catalog.rescan().is_ok() {
            self.show.scenes = self.show.parts.catalog.scenes();
        }
        let Some(index) = self.index_of(name) else { return };
        let shows = |source: &Option<Arc<SourceThread>>| source.as_ref().is_some_and(|source| source.name == *name);
        for k in 0..self.dsks.len() {
            if shows(&self.dsks[k].src) {
                log::info!("{}: saved {}: reloading on KEY {}", self.name, name, k + 1);
                self.load(index, Dest::Dsk(k), false);
            }
        }
        let auto = self.program.transition.auto.is_some();
        let on_pvw = shows(&self.program.pvw);
        let on_pgm = shows(&self.program.pgm);
        if on_pgm && (!pgm_too || auto) {
            self.program.pgm_stale = true;
            log::info!("{}: saved {} (on air: not reloaded now, but when it goes back to preview)", self.name, name);
        } else if on_pgm {
            log::info!("{}: saved {}: reloading on air", self.name, name);
            self.load(index, Dest::Pgm, false);
        }
        if on_pvw && !auto {
            log::info!("{}: saved {}: reloading on preview", self.name, name);
            self.load(index, Dest::Pvw { reloaded: true }, false);
        } else if !on_pgm && !self.dsks.iter().any(|key| shows(&key.src)) {
            log::info!("{}: saved {}", self.name, name);
        }
    }

    /// The catalog index of the scene `id`; one that is not in the catalog (gone with a rescan) is said.
    pub(super) fn scene(&self, id: &SceneId) -> Option<usize> {
        let index = self.index_of(id);
        if index.is_none() {
            log::warn!("{}: {}: no such scene (rescanned?)", self.name, id);
        }
        index
    }

    /// An operator's command.
    pub(super) fn act(&mut self, command: MeCommand) {
        match command {
            MeCommand::Cue { scene: id } => {
                if let Some(index) = self.scene(&id) {
                    self.cue(index);
                }
            }
            MeCommand::Program { scene: id } => {
                if let Some(index) = self.scene(&id) {
                    self.program(index);
                }
            }
            MeCommand::Cut => self.cut(),
            MeCommand::Auto => self.auto(None),
            MeCommand::TransitionBar { position } => self.move_bar(position),
            MeCommand::Dsk { dsk, .. } if dsk.index() >= self.dsks.len() => {}
            MeCommand::Dsk { dsk, command } => self.dsk(dsk.index(), command),
            MeCommand::Brightness { brightness } => self.brightness = brightness,
            MeCommand::FadeToBlack { on } => {
                self.program.transition.set_ftb(on);
                log::info!("{}: {}", self.name, if self.program.transition.ftb_on() { "FTB: to black" } else { "FTB: back" });
            }
            MeCommand::RateUp => self.program.transition.set_rate(self.program.transition.rate().longer()),
            MeCommand::RateDown => self.program.transition.set_rate(self.program.transition.rate().shorter()),
            MeCommand::Automix { automix } => self.set_automix(automix),
            // the desk keeps the palette in the state, which the ME reads (keep_colors.rs)
            MeCommand::KeepColors { .. } => {}
        }
    }

    /// CUT: preview and tied keys on air at once; a running AUTO ends at once (its tied keys too).
    fn cut(&mut self) {
        if self.program.transition.auto.is_some() {
            log::info!("{}: CUT", self.name);
            for key in self.dsks.iter_mut().filter(|key| key.state.tie()) {
                key.state.finish_fade();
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

    /// The transition bar at `position`: preview mixes over program as far as the bar is from where it rests (the scene on
    /// preview starting as its fresh copy when it leaves there); at its other end the take, with the tied keys, and the bar
    /// rests there; back where it rests, nothing changed. Tied keys fade with it. While an AUTO runs, or without preview, it does nothing.
    fn move_bar(&mut self, position: BarPosition) {
        let transition = &self.program.transition;
        if transition.running() || self.program.pvw.is_none() {
            return;
        }
        let (mix, was) = (transition.bar_mix(position), transition.bar());
        if was.is_none() && mix > 0.001 {
            log::info!("{}: transition bar", self.name);
            self.take_fresh();
        }
        if mix >= 0.999 {
            self.program.transition.bar_took();
            self.cut_tied();
            self.swap();
        } else {
            let mix = Some(mix).filter(|mix| *mix > 0.001);
            self.program.transition.set_bar(mix);
            self.keys_follow_bar(mix);
        }
    }

    /// AUTO: preview and tied keys dissolve on air over the rate's seconds (none: a CUT). `rate`: this once, instead of
    /// the ME's own.
    pub(super) fn auto(&mut self, rate: Option<TransitionRate>) {
        if self.program.transition.auto.is_some() || (self.program.pvw.is_none() && !self.tied()) {
            return;
        }
        let taken_at = rate.unwrap_or(self.program.transition.rate());
        let rate = taken_at.secs();
        if rate <= 0.0 {
            self.cut_tied();
            if self.program.pvw.is_some() {
                self.swap();
            }
            return;
        }
        log::info!("{}: AUTO {:.2} s", self.name, rate);
        for key in self.dsks.iter_mut().filter(|key| key.state.tie()) {
            key.auto(rate);
        }
        self.start_keys();
        if self.program.pvw.is_some() {
            self.take_fresh();
            self.program.transition.start_auto(Instant::now(), Some(taken_at).filter(|at| *at != self.program.transition.rate()));
        } else {
            // only keys: their tie is used up now (with a PVW take: when it ends)
            self.dsks.iter_mut().for_each(|key| key.state.set_tie(false));
        }
    }
}
