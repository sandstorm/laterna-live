//! The running sources (source_thread.rs), shared between the MEs: an ME asking for a scene that another ME of the
//! same size runs gets that one, so it renders once per show tick. A saved scene file is a new source (the key holds
//! its save time). Also what loading a scene said last (an error, unsupported ops).
//!
//! Only the MEs ask for sources; the controls (controls.rs) reach every running copy of a scene through `running`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak};
use std::time::SystemTime;

use laterna_base_gl::ShareGroup;
use laterna_core::catalog::Scene;
use laterna_core::show_state::RenderScale;
use parking_lot::Mutex;

use super::me::Log;
use super::source_thread::SourceThread;

/// A running source is shared by the scene file, its save time, the output size and the render scale.
type SourceKey = (PathBuf, Option<SystemTime>, (i32, i32), RenderScale);

/// What a new source gets before its first frame (the scene's control values: controls.rs).
pub type Prime = Box<dyn Fn(&str, &SourceThread) + Send + Sync>;

#[derive(Default)]
pub struct SourceRegistry {
    shared: Mutex<HashMap<SourceKey, Weak<SourceThread>>>,
    /// every source made (shared or held), by id: control values reach them all
    all: Mutex<Vec<(String, Weak<SourceThread>)>>,
    /// per id: the last load error or unsupported ops
    notes: Mutex<HashMap<String, String>>,
    prime: OnceLock<Prime>,
}

pub struct Ask<'a> {
    pub scene: &'a Scene,
    pub size: (i32, i32),
    pub scale: RenderScale,
    /// a new one, not one another ME runs (e.g. to wait at its first frame again)
    pub fresh: bool,
    /// waiting at its first frame (an ME's own: another ME would get it frozen)
    pub held: bool,
}

impl SourceRegistry {
    /// What every new source gets before its first frame (set once).
    pub fn on_new(&self, prime: Prime) {
        let _ = self.prime.set(prime);
    }

    /// The source for `a.scene` at `a.size`: the one an ME of this size already runs (unless fresh), else a new one.
    pub fn source(&self, a: Ask, group: ShareGroup, log: Log, tag: String) -> Result<Arc<SourceThread>, String> {
        let e = a.scene;
        let key = (e.file.clone(), super::source_thread::stamp(&e.file), a.size, a.scale);
        let mut map = self.shared.lock();
        map.retain(|_, w| w.strong_count() > 0);
        if !a.fresh {
            if let Some(s) = map.get(&key).and_then(|w| w.upgrade()).filter(|s| s.healthy()) {
                return Ok(s);
            }
        }
        let s = Arc::new(SourceThread::spawn(e.id.clone(), e.file.to_string_lossy().into_owned(), group, a.size, a.scale, a.held, log, tag)?);
        if let Some(p) = self.prime.get() {
            p(&e.id, &s);
        }
        self.all.lock().push((e.id.clone(), Arc::downgrade(&s)));
        if !a.held {
            map.insert(key, Arc::downgrade(&s));
        }
        Ok(s)
    }

    /// Every running copy of the scene `id`.
    pub fn running(&self, id: &str) -> Vec<Arc<SourceThread>> {
        let mut all = self.all.lock();
        all.retain(|(_, w)| w.strong_count() > 0);
        all.iter().filter(|(i, _)| i == id).filter_map(|(_, w)| w.upgrade()).collect()
    }

    pub fn note(&self, id: &str) -> Option<String> {
        self.notes.lock().get(id).cloned()
    }
    pub fn set_note(&self, id: &str, note: Option<String>) {
        let mut n = self.notes.lock();
        match note {
            Some(s) => n.insert(id.to_string(), s),
            None => n.remove(id),
        };
    }

    /// Shared sources of the scene file `file` (all sizes, all save times).
    #[cfg(test)]
    pub fn live_sources(&self, file: &std::path::Path) -> usize {
        self.shared.lock().iter().filter(|(k, w)| k.0 == file && w.strong_count() > 0).count()
    }
}
