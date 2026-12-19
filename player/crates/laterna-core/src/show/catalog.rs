//! The show's scenes: one column of the grid each, in groups (a group is a folder of the show, its subfolders the
//! scenes). Everyone reads them, nobody changes them but `rescan`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arc_swap::ArcSwap;

use crate::show::config::Group;

/// A scene: one column of the grid, what the operator cues (a cables patch, an ISF shader or Shadertoy code; a
/// source renders it).
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// its folder relative to the show root, '/'-separated
    pub id: String,
    /// its folder's name
    pub name: String,
    /// its group's index
    pub group: usize,
    /// the file it shows (patch.json, image.glsl or *.fs)
    pub file: PathBuf,
}

/// Finds the scenes of the groups (for a show folder: its subfolders).
pub type Scan = Box<dyn Fn(&Path, &[Group]) -> Result<Vec<Scene>, String> + Send + Sync>;

/// The groups and their scenes as last scanned.
pub struct Catalog {
    root: PathBuf,
    groups: Vec<Group>,
    scenes: ArcSwap<Vec<Scene>>,
    /// counts the scans that changed something
    generation: AtomicU64,
    scan: Scan,
}

impl Catalog {
    /// Scans once.
    pub fn new(root: PathBuf, groups: Vec<Group>, scan: Scan) -> Result<Catalog, String> {
        let scenes = scan(&root, &groups)?;
        Ok(Catalog { root, groups, scenes: ArcSwap::from_pointee(scenes), generation: AtomicU64::new(0), scan })
    }

    /// These scenes, never scanned again (tests).
    pub fn fixed(root: PathBuf, groups: Vec<Group>, scenes: Vec<Scene>) -> Catalog {
        let again = scenes.clone();
        Catalog::new(root, groups, Box::new(move |_, _| Ok(again.clone()))).expect("fixed scenes")
    }

    /// The show's folder: ids are relative to it.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// The scenes now (lock-free).
    pub fn scenes(&self) -> Arc<Vec<Scene>> {
        self.scenes.load_full()
    }

    pub fn find(&self, id: &str) -> Option<Scene> {
        self.scenes.load().iter().find(|scene| scene.id == id).cloned()
    }

    /// Looks at the folders again (new or removed scenes); the number of scenes.
    pub fn rescan(&self) -> Result<usize, String> {
        let scenes = (self.scan)(&self.root, &self.groups)?;
        let count = scenes.len();
        self.scenes.store(Arc::new(scenes));
        self.generation.fetch_add(1, Ordering::Relaxed);
        Ok(count)
    }

    /// Changes with every rescan (caches of what is in the folders start again).
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rescan_counts() {
        let n = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(1));
        let k = n.clone();
        let scan: Scan = Box::new(move |_, _| Ok((0..k.load(Ordering::Relaxed)).map(|i| Scene { id: format!("g/{}", i), name: i.to_string(), group: 0, file: PathBuf::new() }).collect()));
        let c = Catalog::new("/show".into(), vec![], scan).unwrap();
        assert_eq!((c.scenes().len(), c.generation()), (1, 0));
        n.store(3, Ordering::Relaxed);
        assert_eq!(c.rescan(), Ok(3));
        assert_eq!((c.scenes().len(), c.generation(), c.find("g/2").map(|e| e.name)), (3, 1, Some("2".into())));
    }
}
