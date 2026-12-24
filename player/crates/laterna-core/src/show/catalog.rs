//! The show's scenes: one column of the grid each, in groups (a group is a folder of the show, its subfolders the
//! scenes). Everyone reads them, nobody changes them but `rescan` and `set_groups`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arc_swap::ArcSwap;
use parking_lot::Mutex;

use crate::show::config::Group;
use laterna_show_types::ids::SceneId;

/// A scene: one column of the grid, what the operator cues (a cables patch, an ISF shader or Shadertoy code; a
/// source renders it).
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// its folder relative to the show root, '/'-separated
    pub id: SceneId,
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
    groups: ArcSwap<Vec<Group>>,
    scenes: ArcSwap<Vec<Scene>>,
    /// counts the scans that changed something
    generation: AtomicU64,
    scan: Scan,
    /// held during a scan: of two at once, the later one has the groups as they are then
    scanning: Mutex<()>,
}

impl Catalog {
    /// Scans once.
    pub fn new(root: PathBuf, groups: Vec<Group>, scan: Scan) -> Result<Catalog, String> {
        let scenes = scan(&root, &groups)?;
        Ok(Catalog { root, groups: ArcSwap::from_pointee(groups), scenes: ArcSwap::from_pointee(scenes), generation: AtomicU64::new(0), scan, scanning: Mutex::new(()) })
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

    /// The groups now (lock-free).
    pub fn groups(&self) -> Arc<Vec<Group>> {
        self.groups.load_full()
    }

    /// The scenes now (lock-free).
    pub fn scenes(&self) -> Arc<Vec<Scene>> {
        self.scenes.load_full()
    }

    pub fn find(&self, scene: &SceneId) -> Option<Scene> {
        self.scenes.load().iter().find(|known| known.id == *scene).cloned()
    }

    /// Looks at the folders again (new or removed scenes); the number of scenes.
    pub fn rescan(&self) -> Result<usize, String> {
        let _scanning = self.scanning.lock();
        let scenes = (self.scan)(&self.root, &self.groups())?;
        let count = scenes.len();
        self.show(scenes);
        Ok(count)
    }

    /// These groups and their scenes from now on. Err: a folder cannot be read or no scene is left, and nothing changed.
    pub fn set_groups(&self, groups: Vec<Group>) -> Result<usize, String> {
        let _scanning = self.scanning.lock();
        let scenes = (self.scan)(&self.root, &groups)?;
        if scenes.is_empty() {
            return Err("there would be no scene left".into());
        }
        let count = scenes.len();
        self.groups.store(Arc::new(groups));
        self.show(scenes);
        Ok(count)
    }

    fn show(&self, scenes: Vec<Scene>) {
        self.scenes.store(Arc::new(scenes));
        self.generation.fetch_add(1, Ordering::Relaxed);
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
        let scan: Scan = Box::new(move |_, _| Ok((0..k.load(Ordering::Relaxed)).map(|i| Scene { id: SceneId(format!("g/{}", i)), name: i.to_string(), group: 0, file: PathBuf::new() }).collect()));
        let c = Catalog::new("/show".into(), vec![], scan).unwrap();
        assert_eq!((c.scenes().len(), c.generation()), (1, 0));
        n.store(3, Ordering::Relaxed);
        assert_eq!(c.rescan(), Ok(3));
        assert_eq!((c.scenes().len(), c.generation(), c.find(&"g/2".into()).map(|e| e.name)), (3, 1, Some("2".into())));
    }

    /// Other groups while the show runs: their scenes, and none of it when one cannot be scanned or none is left.
    #[test]
    fn other_groups() {
        let group = |name: &str| Group { name: name.into(), folder: name.into(), auto_restart: None };
        let scan: Scan = Box::new(|_, groups| {
            if groups.iter().any(|g| g.name == "gone") {
                return Err("gone: no such folder".into());
            }
            let full = groups.iter().enumerate().filter(|(_, g)| g.name != "empty");
            Ok(full.map(|(i, g)| Scene { id: SceneId(format!("{}/a", g.name)), name: "a".into(), group: i, file: PathBuf::new() }).collect())
        });
        let c = Catalog::new("/show".into(), vec![group("led")], scan).unwrap();
        assert_eq!(c.set_groups(vec![group("lt"), group("led")]), Ok(2));
        assert_eq!((c.find(&"led/a".into()).unwrap().group, c.groups()[1].name.as_str()), (1, "led"));
        assert!(c.set_groups(vec![group("gone")]).is_err() && c.set_groups(vec![group("empty")]).is_err());
        assert_eq!((c.groups().len(), c.scenes().len()), (2, 2));
    }
}
