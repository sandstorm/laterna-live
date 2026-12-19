//! Scenes loading for program, preview, a key or a fresh copy, landing where they go once ready, and their render
//! size following the state.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::show::state::RenderScale;

use crate::source::registry::Ask;
use crate::source::{SourceThread, Status};
use super::me::{runs, Me};
use super::program::Dest;
use super::restart_copy::Taken;

impl Me {
    /// Gets scene `i` for `dest` (replacing a load for the same place): the source another ME of this size runs,
    /// or a new one loading on its own thread (`fresh`: always a new one, to wait at its first frame again).
    pub(super) fn load(&mut self, i: usize, dest: Dest, fresh: bool) {
        let e = self.scenes[i].clone();
        // restart on take: the fresh copy waits at its first frame until the take
        let held = matches!(dest, Dest::RestartCopy | Dest::RestartCopyKey(_));
        self.program.loading.retain(|(_, d)| !d.same_place(dest));
        let ask = Ask { scene: &e, size: (self.width, self.height), scale: self.per_frame.scale(&e.id), fresh, held };
        match self.show.sources.source(ask, self.group) {
            Ok(s) => self.program.loading.push((s, dest)),
            Err(err) => log::warn!("{}: {}: {}", self.name, e.id, err),
        }
    }

    /// Loads that finished: to their place (a PVW one waits while AUTO takes the preview on air).
    pub(super) fn land(&mut self) {
        let auto = self.program.transition.auto.is_some();
        let mut k = 0;
        while k < self.program.loading.len() {
            let status = self.program.loading[k].0.status();
            if status == Status::Loading || (status == Status::Ready && auto && matches!(self.program.loading[k].1, Dest::Pvw { .. } | Dest::Pgm)) {
                k += 1;
                continue;
            }
            let (s, dest) = self.program.loading.remove(k);
            if let Status::Failed(err) = status {
                log::warn!("{}: {}: {}", self.name, s.name, err);
                self.show.sources.set_note(&s.name, Some(err));
                continue;
            }
            self.show.sources.set_note(&s.name, s.load_note());
            let p = &mut self.program;
            match dest {
                Dest::Pvw { reloaded } => {
                    if runs(&p.pgm, &s.name) {
                        // went on air meanwhile; with nothing on preview it is on both
                        if p.pvw.is_none() {
                            p.pvw = p.pgm.clone();
                        }
                        continue;
                    }
                    if reloaded {
                        p.reloaded_at = Some(Instant::now());
                    }
                    p.pvw = Some(s);
                }
                Dest::Pgm => {
                    if s.held() {
                        s.start();
                    }
                    let name = s.name.clone();
                    p.pgm = Some(s);
                    p.pgm_stale = false;
                    log::info!("{}: on air: {}", self.name, name);
                }
                Dest::KeyLayer(k) => {
                    let name = s.name.clone();
                    self.keys[k].set_source(s);
                    log::info!("{}: KEY {}: {}", self.name, k + 1, name);
                }
                Dest::RestartCopy => {
                    if p.pvw.as_ref().is_some_and(|v| v.name == s.name) {
                        p.restart_copy.arrive(s);
                    }
                }
                Dest::RestartCopyKey(k) => {
                    let d = &mut self.keys[k];
                    if !d.state.on() && d.src.as_ref().is_some_and(|p| p.name == s.name) {
                        d.restart_copy.arrive(s);
                    }
                }
            }
        }
    }

    /// The PVW row: the scene replaces what is cued once it is loaded (not during AUTO, the cued scene is going on air).
    pub(super) fn cue(&mut self, i: usize) {
        if i >= self.scenes.len() {
            return;
        }
        if self.program.transition.auto.is_some() {
            return log::info!("{}: AUTO in progress: cue after the transition", self.name);
        }
        let name = self.scenes[i].id.clone();
        let p = &mut self.program;
        if runs(&p.pvw, &name) || p.loading.iter().any(|(s, d)| s.name == name && matches!(d, Dest::Pvw { .. })) {
            return;
        }
        // as on an ATEM, the scene on air can be on preview too: the same running copy (restart on take arms a
        // fresh one for the next take)
        if runs(&p.pgm, &name) {
            p.loading.retain(|(_, d)| !matches!(d, Dest::Pvw { .. }));
            p.pvw = p.pgm.clone();
            return log::info!("{}: cued: {} (also on air)", self.name, name);
        }
        self.load(i, Dest::Pvw { reloaded: false }, false);
    }

    /// The PGM row: scene `i` straight on air (a hot cut, once loaded). PVW stays, unless `i` is the cued scene: then it is a CUT.
    pub(super) fn program(&mut self, i: usize) {
        let name = self.scenes[i].id.clone();
        if self.program.transition.auto.is_some() {
            return log::info!("{}: AUTO in progress", self.name);
        }
        if runs(&self.program.pgm, &name) {
            return;
        }
        // as on an ATEM, a PGM button changes only the program (no tied keys, preview stays); the scene on
        // preview goes on air as it is (restart on take: its fresh copy), and stays on preview too
        if runs(&self.program.pvw, &name) {
            self.take_fresh();
            self.program.pgm = self.program.pvw.clone();
            self.program.pgm_stale = false;
            return log::info!("{}: on air: {}", self.name, name);
        }
        self.load(i, Dest::Pgm, false);
    }

    /// Restart on take: the fresh copy of the scene on preview replaces it, starting now (its animation plays from
    /// the start). Before a take.
    pub(super) fn take_fresh(&mut self) {
        let p = &mut self.program;
        let Some(name) = p.pvw.as_ref().map(|v| v.name.clone()) else { return };
        match p.restart_copy.take(&name) {
            Taken::Ready(f) => p.pvw = Some(f),
            Taken::NotYet => log::info!("{}: {}: its fresh copy is not loaded yet, it goes on air as it runs", self.name, name),
            Taken::None => {}
        }
        if let Some(s) = self.program.pvw.as_ref().filter(|s| s.held()) {
            s.start();
        }
    }

    /// Restart on take: a fresh copy of the scene on preview (when it restarts on take), and of each key's source
    /// while the key is off air, loads in the background and waits at its first frame; the take puts it on air
    /// (`take_fresh`, `start_keys`). Preview shows the scene running meanwhile. Once a frame.
    pub(super) fn arm(&mut self) {
        let restarts = |b: &Me, s: &Option<Arc<SourceThread>>| s.as_ref().and_then(|s| b.index_of(&s.name)).filter(|&i| b.per_frame.restart(&b.scenes[i], b.show.catalog.groups()));
        if self.program.transition.auto.is_none() {
            match restarts(self, &self.program.pvw) {
                Some(i) => {
                    if self.program.restart_copy.want(&self.scenes[i].id) {
                        self.load(i, Dest::RestartCopy, true);
                    }
                }
                None => {
                    self.program.restart_copy.clear();
                    self.program.loading.retain(|(_, d)| *d != Dest::RestartCopy);
                }
            }
        }
        for k in 0..self.keys.len() {
            let d = &self.keys[k];
            let want = if d.state.on() || d.state.fading() { None } else { restarts(self, &d.src) };
            match want {
                Some(i) => {
                    let name = self.scenes[i].id.clone();
                    if self.keys[k].restart_copy.want(&name) {
                        self.load(i, Dest::RestartCopyKey(k), true);
                    }
                }
                None if !self.keys[k].state.on() => {
                    self.keys[k].restart_copy.clear();
                    self.program.loading.retain(|(_, d)| *d != Dest::RestartCopyKey(k));
                }
                None => {}
            }
        }
    }

    /// A scene whose render scale changed (setup, ⚙) is loaded again at that size where it is; a waiting fresh copy
    /// is made again. Once a frame.
    pub(super) fn rescale(&mut self) {
        let pf = self.per_frame.clone();
        let stale = |s: &Option<Arc<SourceThread>>| s.as_ref().filter(|s| s.scale != pf.scale(&s.name)).map(|s| (s.name.clone(), pf.scale(&s.name)));
        // only what is wanted now counts as asked for (half, full, half again: loaded again)
        self.program.rescaled.retain(|(n, sc)| pf.scale(n) == *sc);
        let mut todo: Vec<(String, RenderScale, Dest)> = vec![];
        if let Some((n, sc)) = stale(&self.program.pgm) {
            todo.push((n, sc, Dest::Pgm));
        }
        if let Some((n, sc)) = stale(&self.program.pvw) {
            todo.push((n, sc, Dest::Pvw { reloaded: false }));
        }
        for k in 0..self.keys.len() {
            if let Some((n, sc)) = stale(&self.keys[k].src) {
                todo.push((n, sc, Dest::KeyLayer(k)));
            }
            if stale(&self.keys[k].restart_copy.src).is_some() {
                self.keys[k].restart_copy.clear();
            }
        }
        if stale(&self.program.restart_copy.src).is_some() {
            self.program.restart_copy.clear();
        }
        for (name, sc, dest) in todo {
            let busy = self.program.transition.auto.is_some() || self.program.loading.iter().any(|(_, d)| d.same_place(dest));
            let Some(i) = self.index_of(&name) else { continue };
            if busy || !self.program.rescaled.insert((name.clone(), sc)) {
                continue;
            }
            log::info!("{}: {}: rendering at {}", self.name, name, match sc.div { 1 => "full size", 2 => "half size", _ => "a quarter of the size" });
            self.load(i, dest, false);
        }
    }
}
