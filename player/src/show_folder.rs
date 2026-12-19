//! A show folder as laterna-core's `Show`: its scenes scanned (laterna-store-folder), its state in state.json, the
//! scenes loaded by `ContentKinds`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use laterna_core::catalog::Catalog;
use laterna_core::show::Show;
use laterna_core::show_config::Group;
use laterna_store_folder::FolderStore;

use crate::content_loader::ContentKinds;

/// The show in `root` with these groups. `legacy`: (ME name, its folder) of shows from before the groups, whose
/// layout.json files are merged.
pub fn open(root: PathBuf, groups: Vec<Group>, restart_backgrounds: bool, legacy: &[(String, PathBuf)]) -> Result<Show, String> {
    let catalog = Catalog::new(root.clone(), groups, Box::new(|root: &Path, groups: &[Group]| laterna_store_folder::scan(root, groups, crate::content_kinds::content_file)))?;
    if catalog.scenes().is_empty() {
        let folders: Vec<String> = catalog.groups().iter().map(|g| g.folder.display().to_string()).collect();
        return Err(format!("{}: no subfolders with a patch.json, image.glsl or *.fs", folders.join(", ")));
    }
    let store = FolderStore::open(root, legacy.to_vec(), catalog.scenes().to_vec());
    Show::with(catalog, Box::new(store), Arc::new(ContentKinds), restart_backgrounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;
    use crate::content_kinds::content_file;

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
        let show = open(root.clone(), vec![Group { name: "g".into(), folder: root.join("g"), restart: None }], false, &[]).unwrap();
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
        let show = open(root.clone(), groups(), false, &[]).unwrap();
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
        let again = open(root.clone(), groups(), false, &[]).unwrap();
        assert_eq!((again.state.brightness("LED"), again.state.sel().as_deref()), (0.42, Some("bg/01-a")));
        assert_eq!(again.state.read(|s| s.order.clone()), ["lt/03-lt-x"]);
        assert!(open(root.clone(), vec![Group { name: "x".into(), folder: root.join("lt/03-lt-x"), restart: None }], false, &[]).is_err(), "no scenes");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// neoscon-live takes its LED and lower-third groups from the other shows (symlinked folders) and has shaders
    /// of its own; every shader there compiles.
    #[test]
    fn neoscon_live() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/neoscon-live");
        let show = laterna_core::store::ConfigStore::read(&laterna_store_folder::ShowJson::new(&dir)).unwrap();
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
