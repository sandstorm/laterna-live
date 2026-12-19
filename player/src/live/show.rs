//! The show's parts while the switcher runs, each with one job: `Catalog` (the scenes, laterna-core), `State` (what
//! is kept between runs, state.rs), `SourceRegistry` (running sources, shared between the MEs), `Costs`, `Controls`
//! (control values, presets, follows), the beat. The MEs get
//! the catalog, the state's `PerFrame`, the registry, the costs and the beat; the page and the controller the rest.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use laterna_core::catalog::Catalog;
use laterna_core::show_config::Group;
use laterna_core::store::Store;
use laterna_store_folder::FolderStore;
use parking_lot::Mutex;

use super::beat::Beat;
use super::controls::Controls;
use super::costs::Costs;
use crate::content_kinds::{stamp, Kind};
use laterna_core::content_loader::ContentLoader;
use super::sources::SourceRegistry;
use super::state::State;

#[derive(Clone)]
pub struct Show {
    pub catalog: Arc<Catalog>,
    pub state: Arc<State>,
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub controls: Arc<Controls>,
    pub beat: Arc<Beat>,
    shaders: Arc<ShaderWatch>,
}

impl Show {
    /// The show in `root` with these groups; its state in the folder (laterna-store-folder). `legacy`: (ME name, its
    /// folder) of shows from before the groups, whose layout.json files are merged.
    pub fn open(root: PathBuf, groups: Vec<Group>, loader: Arc<dyn ContentLoader>, restart_backgrounds: bool, legacy: &[(String, PathBuf)]) -> Result<Show, String> {
        let l = loader.clone();
        let catalog = Catalog::new(root.clone(), groups, Box::new(move |root: &Path, groups: &[Group]| laterna_store_folder::scan(root, groups, |d| l.find(d))))?;
        if catalog.scenes().is_empty() {
            let folders: Vec<String> = catalog.groups().iter().map(|g| g.folder.display().to_string()).collect();
            return Err(format!("{}: no subfolders with a patch.json, image.glsl or *.fs", folders.join(", ")));
        }
        let store = FolderStore::open(root, legacy.to_vec(), catalog.scenes().to_vec());
        Show::with(catalog, Box::new(store), loader, restart_backgrounds)
    }

    /// The show of `catalog`, its state kept by `store`.
    pub fn with(catalog: Catalog, store: Box<dyn Store>, loader: Arc<dyn ContentLoader>, restart_backgrounds: bool) -> Result<Show, String> {
        let catalog = Arc::new(catalog);
        let state = Arc::new(State::load(store, &catalog.scenes(), restart_backgrounds)?);
        let beat = Arc::new(Beat::new(state.read(|s| s.beat.clone()).unwrap_or_default()));
        let sources = Arc::new(SourceRegistry::new(loader));
        let controls = Controls::new(catalog.clone(), state.clone(), sources.clone(), beat.clone());
        Ok(Show { catalog, state, sources, costs: Default::default(), controls, beat, shaders: Default::default() })
    }

    /// What an ME gets of the show.
    pub fn for_me(&self) -> MeParts {
        MeParts { catalog: self.catalog.clone(), state: self.state.clone(), sources: self.sources.clone(), costs: self.costs.clone(), beat: self.beat.clone() }
    }

    /// Shader folders (ISF, Shadertoy) whose files changed since the last call (looked at every half second at
    /// most); the first call only takes note. Cables patches are saved through the editor, which says so itself.
    pub fn changed_shaders(&self) -> Vec<String> {
        let mut st = self.shaders.0.lock();
        if st.1.is_some_and(|t| t.elapsed().as_secs_f32() < 0.5) {
            return vec![];
        }
        let first = st.1.is_none();
        st.1 = Some(Instant::now());
        let mut out = vec![];
        for e in self.catalog.scenes().iter().filter(|e| Kind::of(&e.file) != Kind::Cables) {
            let now = stamp(&e.file);
            let before = st.0.insert(e.id.clone(), now);
            if !first && before.is_some_and(|b| b != now) {
                out.push(e.id.clone());
            }
        }
        out
    }
}

/// What an ME uses of the show: the scenes, the state (its `PerFrame` in every frame; what was on air), the running
/// sources, the costs it reports, the beat (automix).
#[derive(Clone)]
pub struct MeParts {
    pub catalog: Arc<Catalog>,
    pub state: Arc<State>,
    pub sources: Arc<SourceRegistry>,
    pub costs: Arc<Costs>,
    pub beat: Arc<Beat>,
}

/// Shader folders as last looked at, and when.
#[derive(Default)]
struct ShaderWatch(Mutex<(HashMap<String, Option<SystemTime>>, Option<Instant>)>);

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::content_kinds::content_file;
    use laterna_core::store::testing::MemoryStore;

    /// A show of the group folders in `root` (scanned as the switcher does), its state in memory.
    pub fn show_in_memory(root: &Path, groups: Vec<Group>) -> (Show, Arc<MemoryStore>) {
        let catalog = Catalog::new(root.to_path_buf(), groups, Box::new(|root: &Path, groups: &[Group]| laterna_store_folder::scan(root, groups, content_file))).unwrap();
        let store = Arc::new(MemoryStore::default());
        (Show::with(catalog, Box::new(store.clone()), Arc::new(crate::content_loader::ContentKinds), false).unwrap(), store)
    }

    /// A shader folder whose files change (the .fs, a picture) is reported once; cables patches are not watched.
    #[test]
    fn shader_folders_are_watched() {
        let root = std::env::temp_dir().join(format!("cn-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["g/a", "g/b"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("g/a/a.fs"), "/*{}*/").unwrap();
        std::fs::write(root.join("g/b/patch.json"), "{}").unwrap();
        let (show, _) = show_in_memory(&root, vec![Group { name: "g".into(), folder: root.join("g"), restart: None }]);
        assert!(show.changed_shaders().is_empty(), "the first look only takes note");
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        let touch = |p: &str| std::fs::File::options().write(true).create(true).open(root.join(p)).unwrap().set_modified(later).unwrap();
        touch("g/a/logo.png");
        touch("g/b/patch.json");
        assert!(show.changed_shaders().is_empty(), "not again within half a second");
        std::thread::sleep(std::time::Duration::from_millis(520));
        assert_eq!(show.changed_shaders(), ["g/a"]);
        std::thread::sleep(std::time::Duration::from_millis(520));
        assert!(show.changed_shaders().is_empty(), "once");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A show folder end to end: groups, scenes, the state written to state.json and read back at the next start.
    #[test]
    fn state_kept_in_the_folder() {
        let root = std::env::temp_dir().join(format!("cn-show-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in ["bg/01-a", "lt/03-lt-x"] {
            std::fs::create_dir_all(root.join(p)).unwrap();
            std::fs::write(root.join(p).join("patch.json"), "{}").unwrap();
        }
        let groups = || vec![Group { name: "bg".into(), folder: root.join("bg"), restart: None }, Group { name: "lt".into(), folder: root.join("lt"), restart: Some(true) }];
        let show = Show::open(root.clone(), groups(), Arc::new(crate::content_loader::ContentKinds), false, &[]).unwrap();
        let e = show.catalog.scenes();
        assert_eq!(e.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["bg/01-a", "lt/03-lt-x"]);
        assert!(!show.state.per_frame().restart(&e[0], show.catalog.groups()));
        assert!(show.state.per_frame().restart(&e[1], show.catalog.groups()), "its group restarts");
        show.state.set_layout(laterna_core::show_state::Layout::parse(&serde_json::json!({"order": ["lt/03-lt-x"], "restart": {"bg/01-a": true}})).unwrap());
        show.state.set_brightness("LED", 0.42);
        show.state.set_sel(Some("bg/01-a".into()));
        assert!(show.state.per_frame().restart(&e[0], show.catalog.groups()));
        show.state.flush();
        assert!(root.join("state.json").is_file() && !root.join("layout.json").exists());
        drop(show);
        let again = Show::open(root.clone(), groups(), Arc::new(crate::content_loader::ContentKinds), false, &[]).unwrap();
        assert_eq!((again.state.brightness("LED"), again.state.sel().as_deref()), (0.42, Some("bg/01-a")));
        assert_eq!(again.state.read(|s| s.order.clone()), ["lt/03-lt-x"]);
        assert!(Show::open(root.clone(), vec![Group { name: "x".into(), folder: root.join("lt/03-lt-x"), restart: None }], Arc::new(crate::content_loader::ContentKinds), false, &[]).is_err(), "no scenes");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// neoscon-live takes its LED and lower-third groups from the other shows (symlinked folders) and has shaders
    /// of its own; every shader there compiles.
    #[test]
    fn neoscon_live() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/neoscon-live");
        let show = laterna_store_folder::show_file::read(&dir).unwrap();
        assert_eq!(show.mes.iter().map(|m| (m.name.as_str(), m.config.width, m.config.height)).collect::<Vec<_>>(), [("LED", Some(768), Some(256)), ("STAGE", Some(1920), Some(1080))]);
        let entries = laterna_store_folder::scan(&dir, &show.groups, content_file).unwrap();
        let count = |g: usize| entries.iter().filter(|e| e.group == g).count();
        assert_eq!((count(0), count(1), count(2)), (30, 6, 8), "led, bigscreen, lower thirds");
        assert!(entries.iter().any(|e| e.id == "lowerthirds/03-lt-neoscon-bar"));
        for e in entries.iter().filter(|e| e.group == 1) {
            let src = std::fs::read_to_string(&e.file).unwrap();
            laterna_content_isf::doc::parse(&src).unwrap_or_else(|err| panic!("{}: {}", e.id, err));
        }
    }
}
