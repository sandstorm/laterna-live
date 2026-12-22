//! The running sources (`SourceThread`), shared between the MEs: an ME asking for a scene that another ME of the
//! same size runs gets that one, so it renders once per show tick. A saved scene file is a new source (the key holds
//! its save time). Also what loading a scene said last (an error, unsupported ops).
//!
//! Only the MEs ask for sources; the controls (`show::controls`) reach every running copy of a scene through `running`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak};
use std::time::SystemTime;

use laterna_base_gl::ShareGroup;
use laterna_core::api::command::SceneId;
use laterna_core::ports::{SourceKind, SourceLoader};
use laterna_core::show::catalog::Scene;
use laterna_core::show::state::RenderScale;
use laterna_core::show::timeline::TrackTarget;
use parking_lot::Mutex;

use crate::source::{SourceSpec, SourceThread, TrackLoader, TrackParts};

/// A running source is shared by the scene file, its save time, the output size and the render scale; a
/// timeline's by the track too.
type SourceKey = (PathBuf, Option<SystemTime>, (i32, i32), RenderScale, Option<TrackTarget>);

/// What a new source gets before its first frame (the scene's control values: `show::controls`).
pub type Prime = Box<dyn Fn(&str, &SourceThread) + Send + Sync>;

pub struct SourceRegistry {
    loader: Arc<dyn SourceLoader>,
    shared: Mutex<HashMap<SourceKey, Weak<SourceThread>>>,
    /// every source made (shared or held), by id: control values reach them all
    all: Mutex<Vec<(String, Weak<SourceThread>)>>,
    /// per id: the last load error or unsupported ops
    notes: Mutex<HashMap<String, String>>,
    prime: OnceLock<Prime>,
    /// what a timeline's tracks take of the show
    tracks: OnceLock<TrackParts>,
}

/// What an ME asks the registry for.
pub struct SourceRequest<'a> {
    pub scene: &'a Scene,
    pub size: (i32, i32),
    pub scale: RenderScale,
    /// where it is shown: a timeline's source is its track for that
    pub target: TrackTarget,
    /// a new one, not one another ME runs (e.g. to wait at its first frame again)
    pub fresh: bool,
    /// waiting at its first frame (an ME's own: another ME would get it frozen)
    pub held: bool,
    /// a new one no other ME gets: this one shows it in the colours it keeps
    pub own: bool,
}

impl SourceRegistry {
    pub fn new(loader: Arc<dyn SourceLoader>) -> SourceRegistry {
        SourceRegistry { loader, shared: Default::default(), all: Default::default(), notes: Default::default(), prime: OnceLock::new(), tracks: OnceLock::new() }
    }

    /// What loads the scenes.
    pub fn loader(&self) -> &Arc<dyn SourceLoader> {
        &self.loader
    }

    /// What every new source gets before its first frame (set once).
    pub fn on_new(&self, prime: Prime) {
        let _ = self.prime.set(prime);
    }

    /// The scenes that are timelines play from now on (set once).
    pub fn play_timelines(&self, parts: TrackParts) {
        let _ = self.tracks.set(parts);
    }

    /// What a timeline's clips take of the show (None before `play_timelines`).
    pub fn track_parts(&self) -> Option<TrackParts> {
        self.tracks.get().cloned()
    }

    /// What loads `request`'s scene: a timeline's track, else the loader.
    fn loader_for(&self, request: &SourceRequest) -> Arc<dyn SourceLoader> {
        match self.tracks.get().filter(|_| self.is_timeline(request.scene)) {
            Some(parts) => Arc::new(TrackLoader { parts: parts.clone(), scene: SceneId(request.scene.id.clone()), target: request.target.clone(), size: request.scale.of(request.size.0, request.size.1) }),
            None => self.loader.clone(),
        }
    }

    pub fn is_timeline(&self, scene: &Scene) -> bool {
        self.loader.kind(&scene.file) == SourceKind::Timeline
    }

    /// The source for `request.scene` at `request.size`: the one an ME of this size already runs (unless fresh), else a new
    /// one.
    pub fn source(&self, request: SourceRequest, group: ShareGroup) -> Result<Arc<SourceThread>, String> {
        let scene = request.scene;
        let loader = self.loader_for(&request);
        let track = self.is_timeline(scene).then(|| request.target.clone());
        let key = (scene.file.clone(), loader.stamp(&scene.file), request.size, request.scale, track);
        let mut shared = self.shared.lock();
        shared.retain(|_, source| source.strong_count() > 0);
        if !request.fresh && !request.own {
            if let Some(running) = shared.get(&key).and_then(|source| source.upgrade()).filter(|source| source.healthy()) {
                return Ok(running);
            }
        }
        let spec = SourceSpec { name: scene.id.clone(), file: scene.file.clone(), loader, size: request.size, scale: request.scale, held: request.held };
        let source = Arc::new(SourceThread::spawn(spec, group)?);
        if let Some(prime) = self.prime.get() {
            prime(&scene.id, &source);
        }
        self.all.lock().push((scene.id.clone(), Arc::downgrade(&source)));
        if request.own {
            source.set_own();
        } else if !request.held {
            shared.insert(key, Arc::downgrade(&source));
        }
        Ok(source)
    }

    /// Makes `source` the ME `reader`'s own, so that it can colour it: no other ME gets it from now on. False: another ME
    /// shows it now.
    pub fn take_over(&self, source: &Arc<SourceThread>, reader: usize) -> bool {
        let mut shared = self.shared.lock();
        if source.shown_elsewhere(reader) {
            return false;
        }
        shared.retain(|_, kept| !std::ptr::eq(kept.as_ptr(), Arc::as_ptr(source)));
        source.set_own();
        true
    }

    /// Every running copy of the scene `id`.
    pub fn running(&self, id: &str) -> Vec<Arc<SourceThread>> {
        let mut all = self.all.lock();
        all.retain(|(_, source)| source.strong_count() > 0);
        all.iter().filter(|(scene, _)| scene == id).filter_map(|(_, source)| source.upgrade()).collect()
    }

    pub fn note(&self, id: &str) -> Option<String> {
        self.notes.lock().get(id).cloned()
    }
    pub fn set_note(&self, id: &str, note: Option<String>) {
        let mut notes = self.notes.lock();
        match note {
            Some(note) => notes.insert(id.to_string(), note),
            None => notes.remove(id),
        };
    }

    /// Shared sources of the scene file `file` (all sizes, all save times).
    #[cfg(test)]
    pub fn live_sources(&self, file: &std::path::Path) -> usize {
        self.shared.lock().iter().filter(|(k, w)| k.0 == file && w.strong_count() > 0).count()
    }
}
