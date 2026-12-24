//! Scenes loading for program, preview, a key or a fresh copy, landing where they go once ready, and their render
//! size following the state.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::show::ids::SceneId;
use laterna_core::show::ids::DskId;
use laterna_core::show::state::RenderScale;
use laterna_core::show::timeline::TrackTarget;

use crate::source::registry::SourceRequest;
use crate::source::{SourceThread, Status};
use super::me::{runs, Me};
use super::program::Dest;
use super::restart_copy::Taken;

impl Me {
    /// Gets scene `index` for `dest` (replacing a load for the same place): the source another ME of this size runs,
    /// or a new one loading on its own thread (`fresh`: always a new one, to wait at its first frame again).
    pub(super) fn load(&mut self, index: usize, dest: Dest, fresh: bool) {
        let scene = self.show.scenes[index].clone();
        // restart on take: the fresh copy waits at its first frame until the take
        let held = matches!(dest, Dest::RestartCopy | Dest::RestartCopyDsk(_));
        self.program.loading.retain(|(_, loading_for)| !loading_for.same_place(dest));
        let palette = self.show.per_frame.palette(&self.name).filter(|_| dest.colored() && !self.show.per_frame.is_key(&scene.id)).cloned();
        let dsk = match dest {
            Dest::Dsk(k) | Dest::RestartCopyDsk(k) => Some(DskId(k as u8)),
            _ => None,
        };
        let target = TrackTarget { me: self.name.clone(), dsk };
        let request = SourceRequest { target, scene: &scene, size: (self.width, self.height), scale: self.show.per_frame.scale(&scene.id), fresh, held, own: palette.is_some() };
        match self.show.parts.sources.source(request, self.gl.share_group()) {
            Ok(source) => {
                if palette.is_some() {
                    source.set_palette(palette);
                }
                self.program.loading.push((source, dest))
            }
            Err(e) => log::warn!("{}: {}: {}", self.name, scene.id, e),
        }
    }

    /// Loads that finished: to their place (a PVW one waits while AUTO takes the preview on air).
    pub(super) fn land(&mut self) {
        let auto = self.program.transition.auto.is_some();
        let mut k = 0;
        while k < self.program.loading.len() {
            let (source, dest) = &self.program.loading[k];
            let status = source.status();
            let waits_for_auto = auto && matches!(dest, Dest::Pvw { .. } | Dest::Pgm);
            if status == Status::Loading || (status == Status::Ready && waits_for_auto) {
                k += 1;
                continue;
            }
            let (source, dest) = self.program.loading.remove(k);
            if let Status::Failed(e) = status {
                log::warn!("{}: {}: {}", self.name, source.name, e);
                self.show.parts.sources.set_note(source.name.as_str(), Some(e));
                continue;
            }
            self.show.parts.sources.set_note(source.name.as_str(), source.load_note());
            self.put(source, dest);
        }
    }

    /// A loaded source to its place, unless that place no longer wants it.
    fn put(&mut self, source: Arc<SourceThread>, dest: Dest) {
        let program = &mut self.program;
        match dest {
            Dest::Pvw { reloaded } => {
                if runs(&program.pgm, &source.name) {
                    // went on air meanwhile; with nothing on preview it is on both
                    if program.pvw.is_none() {
                        program.pvw = program.pgm.clone();
                    }
                    return;
                }
                if reloaded {
                    program.reloaded_at = Some(Instant::now());
                }
                program.pvw = Some(source);
            }
            Dest::Pgm => {
                if source.held() {
                    source.start();
                }
                log::info!("{}: on air: {}", self.name, source.name);
                program.pgm = Some(source);
                program.pgm_stale = false;
            }
            Dest::Dsk(k) => {
                log::info!("{}: KEY {}: {}", self.name, k + 1, source.name);
                self.dsks[k].set_source(source);
            }
            Dest::RestartCopy => {
                if program.pvw.as_ref().is_some_and(|pvw| pvw.name == source.name) {
                    program.restart_copy.arrive(source);
                }
            }
            Dest::RestartCopyDsk(k) => {
                let key = &mut self.dsks[k];
                if !key.state.on() && key.src.as_ref().is_some_and(|shown| shown.name == source.name) {
                    key.restart_copy.arrive(source);
                }
            }
        }
    }

    /// The PVW row: the scene replaces what is cued once it is loaded (not during AUTO, the cued scene is going on air).
    pub(super) fn cue(&mut self, index: usize) {
        if index >= self.show.scenes.len() {
            return;
        }
        if self.program.transition.auto.is_some() {
            return log::info!("{}: AUTO in progress: cue after the transition", self.name);
        }
        let name = self.show.scenes[index].id.clone();
        let program = &mut self.program;
        let loading_for_pvw = program.loading.iter().any(|(source, dest)| source.name == name && matches!(dest, Dest::Pvw { .. }));
        if runs(&program.pvw, &name) || loading_for_pvw {
            return;
        }
        // as on an ATEM, the scene on air can be on preview too: the same running copy (restart on take arms a
        // fresh one for the next take)
        if runs(&program.pgm, &name) {
            program.loading.retain(|(_, dest)| !matches!(dest, Dest::Pvw { .. }));
            program.pvw = program.pgm.clone();
            return log::info!("{}: cued: {} (also on air)", self.name, name);
        }
        self.load(index, Dest::Pvw { reloaded: false }, false);
    }

    /// The PGM row: scene `index` straight on air (a hot cut, once loaded). PVW stays, unless it is the cued scene:
    /// then it is a CUT.
    pub(super) fn program(&mut self, index: usize) {
        let name = self.show.scenes[index].id.clone();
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
        self.load(index, Dest::Pgm, false);
    }

    /// Restart on take: the fresh copy of the scene on preview replaces it, starting now (its animation plays from
    /// the start). Before a take.
    pub(super) fn take_fresh(&mut self) {
        let program = &mut self.program;
        let Some(name) = program.pvw.as_ref().map(|pvw| pvw.name.clone()) else { return };
        match program.restart_copy.take(&name) {
            Taken::Ready(fresh) => program.pvw = Some(fresh),
            Taken::NotYet => log::info!("{}: {}: its fresh copy is not loaded yet, it goes on air as it runs", self.name, name),
            Taken::None => {}
        }
        if let Some(pvw) = self.program.pvw.as_ref().filter(|pvw| pvw.held()) {
            pvw.start();
        }
    }

    /// Restart on take: a fresh copy of the scene on preview (when it restarts on take), and of each key's source
    /// while the key is off air, loads in the background and waits at its first frame; the take puts it on air
    /// (`take_fresh`, `start_keys`). Preview shows the scene running meanwhile. Once a frame.
    pub(super) fn arm(&mut self) {
        // (not while the bar mixes: the scene on preview is already the fresh copy that goes on air)
        if !self.program.transition.busy() {
            match self.restarts_on_take(&self.program.pvw) {
                Some(index) => {
                    if self.program.restart_copy.want(&self.show.scenes[index].id) {
                        self.load(index, Dest::RestartCopy, true);
                    }
                }
                None => {
                    self.program.restart_copy.clear();
                    self.program.loading.retain(|(_, dest)| *dest != Dest::RestartCopy);
                }
            }
        }
        for k in 0..self.dsks.len() {
            let key = &self.dsks[k];
            let want = if key.state.on() || key.state.fading() { None } else { self.restarts_on_take(&key.src) };
            match want {
                Some(index) => {
                    let name = self.show.scenes[index].id.clone();
                    if self.dsks[k].restart_copy.want(&name) {
                        self.load(index, Dest::RestartCopyDsk(k), true);
                    }
                }
                None if !self.dsks[k].state.on() => {
                    self.dsks[k].restart_copy.clear();
                    self.program.loading.retain(|(_, dest)| *dest != Dest::RestartCopyDsk(k));
                }
                None => {}
            }
        }
    }

    /// The catalog index of the source's scene, if that restarts on take (a timeline never does: it goes on).
    fn restarts_on_take(&self, source: &Option<Arc<SourceThread>>) -> Option<usize> {
        let index = self.index_of(&source.as_ref()?.name)?;
        if self.show.parts.sources.is_timeline(&self.show.scenes[index]) {
            return None;
        }
        self.show.per_frame.auto_restart(&self.show.scenes[index], &self.show.parts.catalog.groups()).0.then_some(index)
    }

    /// A scene whose render scale changed (setup, ⚙) is loaded again at that size where it is; a waiting fresh copy
    /// is made again. Once a frame.
    pub(super) fn rescale(&mut self) {
        let per_frame = self.show.per_frame.clone();
        // the scene and the scale it should have, if it has another
        let stale = |source: &Option<Arc<SourceThread>>| {
            let source = source.as_ref()?;
            let wanted = per_frame.scale(&source.name);
            (source.scale != wanted).then(|| (source.name.clone(), wanted))
        };
        // only what is wanted now counts as asked for (half, full, half again: loaded again)
        self.program.rescaled.retain(|(scene, scale)| per_frame.scale(scene) == *scale);
        let mut todo: Vec<(SceneId, RenderScale, Dest)> = vec![];
        if let Some((scene, scale)) = stale(&self.program.pgm) {
            todo.push((scene, scale, Dest::Pgm));
        }
        if let Some((scene, scale)) = stale(&self.program.pvw) {
            todo.push((scene, scale, Dest::Pvw { reloaded: false }));
        }
        for k in 0..self.dsks.len() {
            if let Some((scene, scale)) = stale(&self.dsks[k].src) {
                todo.push((scene, scale, Dest::Dsk(k)));
            }
            if stale(&self.dsks[k].restart_copy.src).is_some() {
                self.dsks[k].restart_copy.clear();
            }
        }
        if stale(&self.program.restart_copy.src).is_some() {
            self.program.restart_copy.clear();
        }
        for (name, scale, dest) in todo {
            let busy = self.program.transition.auto.is_some() || self.program.loading.iter().any(|(_, loading_for)| loading_for.same_place(dest));
            let Some(index) = self.index_of(&name) else { continue };
            if busy || !self.program.rescaled.insert((name.clone(), scale)) {
                continue;
            }
            let size = match scale.div {
                1 => "full size",
                2 => "half size",
                _ => "a quarter of the size",
            };
            log::info!("{}: {}: rendering at {}", self.name, name, size);
            self.load(index, dest, false);
        }
    }
}
