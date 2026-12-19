//! Program and preview: what is on air and what is cued, AUTO / CUT / FTB (`Transition`), restart on take (a fresh
//! copy waiting at its first frame: `RestartCopy`), the scenes loading and where they go (`Dest`), reloading what was
//! saved. As on an ATEM: CUT swaps PGM and PVW, AUTO dissolves PVW over PGM at the rate and then swaps them, FTB fades
//! the program (and its keys) to black.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::{MeCommand, SceneId};

use crate::source::registry::Ask;
use crate::source::{RenderScale, SourceThread, Status};
use super::me::{runs, Me};

/// Where a scene that is loading goes once it is ready.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dest {
    /// preview; `reloaded`: a save reloaded it (the multiview says so)
    Pvw { reloaded: bool },
    /// straight on air (hot cut, a save reloading the scene on air)
    Pgm,
    /// the source of key layer k
    KeyLayer(usize),
    /// restart on take: a fresh copy of the scene on preview, waiting at its first frame for the take
    RestartCopy,
    /// the same for key k's source (while the key is off air)
    RestartCopyKey(usize),
}

impl Dest {
    /// a new load for the same place replaces the pending one
    pub fn same_place(self, o: Dest) -> bool {
        match (self, o) {
            (Dest::Pvw { .. }, Dest::Pvw { .. }) | (Dest::Pgm, Dest::Pgm) => true,
            (Dest::KeyLayer(a), Dest::KeyLayer(b)) | (Dest::RestartCopyKey(a), Dest::RestartCopyKey(b)) => a == b,
            (Dest::RestartCopy, Dest::RestartCopy) => true,
            _ => false,
        }
    }
}

/// AUTO and FTB: when the AUTO began, its rate, and how far the program has faded to black.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    auto: Option<Instant>,
    /// AUTO's and FTB's seconds
    rate: f64,
    /// FTB is on (the fade goes to black), or off (back)
    ftb_on: bool,
    /// 0: none, 1: black
    ftb: f64,
}

impl Transition {
    /// No AUTO, no FTB; AUTO and FTB take `rate` seconds.
    pub fn new(rate: f64) -> Transition {
        Transition { auto: None, rate, ftb_on: false, ftb: 0.0 }
    }

    /// An AUTO is running.
    pub fn running(&self) -> bool {
        self.auto.is_some()
    }

    /// AUTO's and FTB's seconds.
    pub fn rate(&self) -> f64 {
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

    /// An AUTO begins at `now`.
    pub fn start_auto(&mut self, now: Instant) {
        self.auto = Some(now);
    }

    /// The AUTO is over (the take).
    pub fn end_auto(&mut self) {
        self.auto = None;
    }

    /// FTB on, or off again.
    pub fn toggle_ftb(&mut self) {
        self.ftb_on = !self.ftb_on;
    }

    /// The rate `by` seconds longer (up to 10 s), or shorter (negative, down to 0).
    pub fn rate_by(&mut self, by: f64) {
        self.rate = if by > 0.0 { (self.rate + by).min(10.0) } else { (self.rate + by).max(0.0) };
    }

    /// AUTO's mix at `now` (0..1), None without one.
    pub fn mix(&self, now: Instant) -> Option<f64> {
        self.auto.map(|t| (now.duration_since(t).as_secs_f64() / self.rate.max(1e-6)).min(1.0))
    }

    /// One frame on (`dt` seconds since the last): FTB a step further. The mix of PVW over PGM for this frame, and
    /// whether the AUTO is over (then the take is due and the mix is 0 again).
    pub fn step(&mut self, now: Instant, dt: f64) -> (f64, bool) {
        let step = if self.rate <= 0.0 { 1.0 } else { dt / self.rate };
        self.ftb = if self.ftb_on { (self.ftb + step).min(1.0) } else { (self.ftb - step).max(0.0) };
        match self.auto.map(|t| now.duration_since(t).as_secs_f64() / self.rate.max(1e-6)) {
            Some(m) if m >= 1.0 => (0.0, true),
            Some(m) => (m, false),
            None => (0.0, false),
        }
    }
}

/// Restart on take: a fresh copy of a scene, loading in the background and then waiting at its first frame for
/// the take (PVW's scene, an off-air key's source).
#[derive(Default)]
pub struct RestartCopy {
    pub src: Option<Arc<SourceThread>>,
    /// the scene it was asked for
    scene: Option<String>,
}

/// What a take finds of a fresh copy.
pub enum Taken {
    /// loaded: started now, it replaces the running one
    Ready(Arc<SourceThread>),
    /// asked for, still loading
    NotYet,
    None,
}

impl RestartCopy {
    /// Asks for a fresh copy of `scene`; true when it was not asked for yet (then the caller loads it).
    pub fn want(&mut self, scene: &str) -> bool {
        if self.scene.as_deref() == Some(scene) {
            return false;
        }
        self.src = None;
        self.scene = Some(scene.to_string());
        true
    }

    pub fn clear(&mut self) {
        self.src = None;
        self.scene = None;
    }

    /// A loaded copy: kept when it is the one asked for.
    pub fn arrive(&mut self, s: Arc<SourceThread>) {
        if self.scene.as_deref() == Some(s.name.as_str()) {
            self.src = Some(s);
        }
    }

    /// The take of `scene`: its copy, started, if it is ready; nothing is asked for afterwards.
    pub fn take(&mut self, scene: &str) -> Taken {
        let asked = self.scene.take().is_some_and(|p| p == scene);
        match self.src.take().filter(|f| f.name == scene && f.status() == Status::Ready) {
            Some(f) => {
                f.start();
                Taken::Ready(f)
            }
            None if asked => Taken::NotYet,
            None => Taken::None,
        }
    }
}

/// What is on air and on preview, and what is on its way there.
pub struct Program {
    pub pgm: Option<Arc<SourceThread>>,
    pub pvw: Option<Arc<SourceThread>>,
    /// restart on take: a fresh copy of the scene on preview, waiting at its first frame (`arm`)
    pub restart_copy: RestartCopy,
    /// scenes loading on their threads, and where they go
    pub loading: Vec<(Arc<SourceThread>, Dest)>,
    pub transition: Transition,
    /// the program was saved in the editor while on air: loaded again once it is back on preview
    pub pgm_stale: bool,
    /// see MeView::reloaded
    pub reloaded_at: Option<Instant>,
    /// render scales already asked for, per scene (a load that fails is not tried again every frame)
    rescaled: HashSet<(String, RenderScale)>,
}

impl Program {
    pub fn new(rate: f64) -> Program {
        Program {
            pgm: None,
            pvw: None,
            restart_copy: RestartCopy::default(),
            loading: vec![],
            transition: Transition::new(rate),
            pgm_stale: false,
            reloaded_at: None,
            rescaled: HashSet::new(),
        }
    }

    /// Loading something for the preview (which automix waits for).
    pub fn cueing(&self) -> bool {
        self.loading.iter().any(|(_, d)| matches!(d, Dest::Pvw { .. }))
    }
}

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
    fn program(&mut self, i: usize) {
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
    fn take_fresh(&mut self) {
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
    pub(super) fn edit_value(&mut self, scene: &str, param: &str, value: serde_json::Value, on_air: bool) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn auto_mixes_then_takes() {
        let t0 = Instant::now();
        let mut t = Transition { auto: Some(t0), rate: 2.0, ftb_on: false, ftb: 0.0 };
        assert_eq!(t.step(t0 + Duration::from_millis(500), 0.02), (0.25, false));
        assert_eq!(t.mix(t0 + Duration::from_secs(1)), Some(0.5));
        assert_eq!(t.step(t0 + Duration::from_secs(2), 0.02), (0.0, true), "over: the take");
        assert_eq!(Transition { auto: None, ..t }.step(t0, 0.02), (0.0, false));
    }

    #[test]
    fn ftb_fades_at_the_rate() {
        let now = Instant::now();
        let mut t = Transition { auto: None, rate: 1.0, ftb_on: true, ftb: 0.0 };
        for _ in 0..5 {
            t.step(now, 0.1);
        }
        assert!((t.ftb - 0.5).abs() < 1e-9);
        t.ftb_on = false;
        t.step(now, 1.0);
        assert_eq!(t.ftb, 0.0, "back, not below");
        t.rate = 0.0;
        t.ftb_on = true;
        t.step(now, 0.01);
        assert_eq!(t.ftb, 1.0, "rate 0: at once");
    }

    #[test]
    fn a_new_load_replaces_one_for_the_same_place() {
        assert!(Dest::Pvw { reloaded: true }.same_place(Dest::Pvw { reloaded: false }));
        assert!(Dest::KeyLayer(1).same_place(Dest::KeyLayer(1)));
        assert!(!Dest::KeyLayer(1).same_place(Dest::KeyLayer(2)));
        assert!(!Dest::Pgm.same_place(Dest::RestartCopy));
    }
}
