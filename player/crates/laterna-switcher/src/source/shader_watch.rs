//! `ShaderWatch`: which shader folders changed on disk.

use std::collections::HashMap;
use std::time::{Instant, SystemTime};

use laterna_core::ports::SourceLoader;
use laterna_core::show::catalog::Catalog;
use laterna_show_types::ids::SceneId;

/// The files the loader watches as last looked at, and when.
#[derive(Default)]
pub struct ShaderWatch {
    stamps: HashMap<SceneId, Option<SystemTime>>,
    looked: Option<Instant>,
}

impl ShaderWatch {
    /// Scenes the loader watches (`SourceLoader::watched`) whose stamp changed since the last call (looked at every
    /// half second at most); the first call only takes note.
    pub fn changed(&mut self, catalog: &Catalog, loader: &dyn SourceLoader) -> Vec<SceneId> {
        if self.looked.is_some_and(|looked| looked.elapsed().as_secs_f32() < 0.5) {
            return vec![];
        }
        let first = self.looked.is_none();
        self.looked = Some(Instant::now());
        let mut changed = vec![];
        for scene in catalog.scenes().iter().filter(|scene| loader.watched(&scene.file)) {
            let stamp = loader.stamp(&scene.file);
            let before = self.stamps.insert(scene.id.clone(), stamp);
            if !first && before.is_some_and(|before| before != stamp) {
                changed.push(scene.id.clone());
            }
        }
        changed
    }
}
