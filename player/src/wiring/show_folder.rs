//! A show folder's scenes as laterna-core's `Catalog`, scanned by laterna-store-folder.

use std::path::{Path, PathBuf};

use laterna_core::show::catalog::Catalog;
use laterna_core::show::config::Group;

/// The scenes of the show in `root` with these groups.
pub fn catalog(root: PathBuf, groups: Vec<Group>) -> Result<Catalog, String> {
    let catalog = Catalog::new(root, groups, Box::new(|root: &Path, groups: &[Group]| laterna_store_folder::scan(root, groups, crate::wiring::source_kinds::source_file)))?;
    if catalog.scenes().is_empty() {
        let folders: Vec<String> = catalog.groups().iter().map(|g| g.folder.display().to_string()).collect();
        return Err(format!("{}: no subfolders with a patch.json, image.glsl, timeline.json or *.fs", folders.join(", ")));
    }
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::wiring::source_loader::SourceKinds;
    use laterna_core::show::settings::AutoRestart;
    use laterna_core::show::state::{Arrangement, SceneLook, SettingsCommand, State};
    use laterna_source::Env;
    use laterna_store_folder::FolderStore;
    use laterna_switcher::source::ShaderWatch;
    const RENDER: Env = Env::render(Env::PROTOCOL_SEED);
    use laterna_show_mixing::{Brightness, MeOnAir};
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
        let catalog = catalog(root.clone(), vec![Group { name: "g".into(), folder: root.join("g"), auto_restart: None }]).unwrap();
        let (loader, mut watch) = (SourceKinds::new(RENDER), ShaderWatch::default());
        let mut changed = || watch.changed(&catalog, &loader);
        assert!(changed().is_empty(), "the first look only takes note");
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        let touch = |p: &str| std::fs::File::options().write(true).create(true).open(root.join(p)).unwrap().set_modified(later).unwrap();
        touch("g/a/logo.png");
        touch("g/b/patch.json");
        assert!(changed().is_empty(), "not again within half a second");
        std::thread::sleep(std::time::Duration::from_millis(520));
        assert_eq!(changed(), ["g/a"]);
        std::thread::sleep(std::time::Duration::from_millis(520));
        assert!(changed().is_empty(), "once");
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
        let open = || {
            let catalog = catalog(root.clone(), groups()).unwrap();
            let state = State::load(Arc::new(FolderStore::open(root.clone())), &catalog.scenes(), AutoRestart(false)).unwrap();
            (catalog, state)
        };
        let (shown, state) = open();
        let e = shown.scenes();
        assert_eq!(e.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["bg/01-a", "lt/03-lt-x"]);
        assert!(!state.per_frame().auto_restart(&e[0], &shown.groups()).0);
        assert!(state.per_frame().auto_restart(&e[1], &shown.groups()).0, "its group restarts");
        let arrangement = Arrangement::parse(&serde_json::json!({"order": ["lt/03-lt-x"]})).unwrap();
        state.command(SettingsCommand::SetArrangement { arrangement }).unwrap();
        let look = SceneLook { auto_restart: Some(AutoRestart(true)), ..Default::default() };
        state.command(SettingsCommand::SetLook { scene: "bg/01-a".into(), look }).unwrap();
        state.keep_me(&"LED".into(), MeOnAir::default().with_brightness(Brightness::new(0.42)));
        state.command(SettingsCommand::Select { scene: Some("bg/01-a".into()) }).unwrap();
        assert!(state.per_frame().auto_restart(&e[0], &shown.groups()).0);
        state.flush();
        assert!(root.join("state.json").is_file() && !root.join("layout.json").exists());
        drop(state);
        let (_, again) = open();
        assert_eq!((again.brightness(&"LED".into()), again.selected()), (Brightness::new(0.42), Some("bg/01-a".into())));
        assert_eq!(again.read(|s| s.arrangement().order.clone()), [laterna_show_types::ids::SceneId::from("lt/03-lt-x")]);
        assert!(catalog(root.clone(), vec![Group { name: "x".into(), folder: root.join("lt/03-lt-x"), auto_restart: None }]).is_err(), "no scenes");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The showcase: every group of its show.json has its scenes, and every ISF shader of the big screen compiles.
    #[test]
    fn showcase() {
        use laterna_core::show::routing::me_edit::PictureSide;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/showcase");
        let show = laterna_core::ports::ConfigStore::read(&laterna_store_folder::ShowJson::new(&dir)).unwrap();
        assert_eq!(show.mes.iter().map(|m| (m.name.as_str(), m.config.width.map(PictureSide::pixels), m.config.height.map(PictureSide::pixels))).collect::<Vec<_>>(), [("STAGE", Some(1920), Some(1080)), ("LED", Some(768), Some(256))]);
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
