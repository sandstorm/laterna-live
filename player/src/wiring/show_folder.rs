//! A show folder as laterna-core's `Show`: its scenes scanned (laterna-store-folder), its state in state.json, the
//! scenes loaded by `SourceKinds`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use laterna_core::show::catalog::Catalog;
use laterna_switcher::show::Show;
use laterna_core::show::config::Group;
use laterna_core::show::settings::AutoRestart;
use laterna_source::Env;
use laterna_store_folder::FolderStore;

use crate::wiring::source_loader::SourceKinds;

/// The show in `root` with these groups, its state kept in `store`, its sources loaded in `env`.
pub fn open(root: PathBuf, groups: Vec<Group>, auto_restart_all: AutoRestart, store: FolderStore, env: Env) -> Result<Show, String> {
    let catalog = Catalog::new(root, groups, Box::new(|root: &Path, groups: &[Group]| laterna_store_folder::scan(root, groups, crate::wiring::source_kinds::source_file)))?;
    if catalog.scenes().is_empty() {
        let folders: Vec<String> = catalog.groups().iter().map(|g| g.folder.display().to_string()).collect();
        return Err(format!("{}: no subfolders with a patch.json, image.glsl, timeline.json or *.fs", folders.join(", ")));
    }
    Show::with(catalog, Box::new(store), Arc::new(SourceKinds::new(env)), auto_restart_all)
}

#[cfg(test)]
mod tests {
    use super::*;
    const RENDER: Env = Env::render(Env::PROTOCOL_SEED);
    use laterna_core::show::brightness::Brightness;
    use std::time::SystemTime;
    use crate::wiring::source_kinds::source_file;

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
        let show = open(root.clone(), vec![Group { name: "g".into(), folder: root.join("g"), auto_restart: None }], AutoRestart(false), FolderStore::open(root.clone()), RENDER).unwrap();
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
        let groups = || vec![Group { name: "bg".into(), folder: root.join("bg"), auto_restart: None }, Group { name: "lt".into(), folder: root.join("lt"), auto_restart: Some(AutoRestart(true)) }];
        let show = open(root.clone(), groups(), AutoRestart(false), FolderStore::open(root.clone()), RENDER).unwrap();
        let e = show.catalog.scenes();
        assert_eq!(e.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["bg/01-a", "lt/03-lt-x"]);
        assert!(!show.state.per_frame().auto_restart(&e[0], &show.catalog.groups()).0);
        assert!(show.state.per_frame().auto_restart(&e[1], &show.catalog.groups()).0, "its group restarts");
        show.state.set_arrangement(laterna_core::show::state::Arrangement::parse(&serde_json::json!({"order": ["lt/03-lt-x"]})).unwrap());
        show.state.set_look(&"bg/01-a".into(), laterna_core::show::state::SceneLook { auto_restart: Some(AutoRestart(true)), ..Default::default() });
        show.state.set_brightness(&"LED".into(), Brightness::new(0.42));
        show.state.set_selected(Some("bg/01-a".into()));
        assert!(show.state.per_frame().auto_restart(&e[0], &show.catalog.groups()).0);
        show.state.flush();
        assert!(root.join("state.json").is_file() && !root.join("layout.json").exists());
        drop(show);
        let again = open(root.clone(), groups(), AutoRestart(false), FolderStore::open(root.clone()), RENDER).unwrap();
        assert_eq!((again.state.brightness(&"LED".into()), again.state.selected()), (Brightness::new(0.42), Some("bg/01-a".into())));
        assert_eq!(again.state.read(|s| s.arrangement().order.clone()), [laterna_show_types::ids::SceneId::from("lt/03-lt-x")]);
        assert!(open(root.clone(), vec![Group { name: "x".into(), folder: root.join("lt/03-lt-x"), auto_restart: None }], AutoRestart(false), FolderStore::open(root.clone()), RENDER).is_err(), "no scenes");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The showcase: every group of its show.json has its scenes, and every ISF shader of the big screen compiles.
    #[test]
    fn showcase() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/showcase");
        let show = laterna_core::ports::ConfigStore::read(&laterna_store_folder::ShowJson::new(&dir)).unwrap();
        assert_eq!(show.mes.iter().map(|m| (m.name.as_str(), m.config.width, m.config.height)).collect::<Vec<_>>(), [("STAGE", Some(1920), Some(1080)), ("LED", Some(768), Some(256))]);
        let entries = laterna_store_folder::scan(&dir, &show.groups, source_file).unwrap();
        let bigscreen = show.groups.iter().position(|g| g.folder.ends_with("bigscreen")).unwrap();
        assert!((0..show.groups.len()).all(|g| entries.iter().any(|e| e.group == g)), "a group without scenes");
        assert!(entries.iter().any(|e| e.id == "lowerthirds/03-lt-neoscon-bar"));
        assert_eq!(entries[0].id, "static/static-color", "the plain colour first");
        for e in entries.iter().filter(|e| e.group == bigscreen) {
            let src = std::fs::read_to_string(&e.file).unwrap();
            laterna_source_isf::doc::parse(&src).unwrap_or_else(|err| panic!("{}: {}", e.id, err));
        }
    }
}
