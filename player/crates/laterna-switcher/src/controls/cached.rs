//! Answers about files, cached for a while (asked many times a second).

use std::collections::HashMap;

use laterna_show_types::ids::SceneId;
use parking_lot::Mutex;

/// How old an answer about a file may be.
pub(super) const LOOK: std::time::Duration = std::time::Duration::from_millis(500);

/// What was found in the file system, by scene, looked at again after LOOK (asked many times a second).
pub(super) struct Cached<T>(Mutex<HashMap<SceneId, (std::time::Instant, T)>>);

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Cached(Default::default())
    }
}

impl<T: Clone> Cached<T> {
    pub(super) fn get(&self, scene: &SceneId, look: impl FnOnce() -> T) -> T {
        if let Some((_, v)) = self.0.lock().get(scene).filter(|(t, _)| t.elapsed() < LOOK) {
            return v.clone();
        }
        // (not under the lock: a slow disk holds up this caller only)
        let v = look();
        self.0.lock().insert(scene.clone(), (std::time::Instant::now(), v.clone()));
        v
    }
}
