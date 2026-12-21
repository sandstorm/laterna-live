//! Setup's screen "Show": the folders of scenes in the show and those that are not.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::Group;

use crate::show_folder::{FoundShow, ShowFiles, ShowFolder};
use crate::ui_state::show_setup::{show_setup, SceneFolder};

struct Disk;

impl ShowFolder for Disk {
    fn files(&self) -> ShowFiles {
        ShowFiles { folder: "/shows/gig".into(), config: Some("/shows/gig/show.json".into()), state: "/shows/gig/state.json".into(), log: None }
    }
    fn folders_with_scenes(&self) -> Vec<(String, usize)> {
        vec![("led".into(), 2), ("old".into(), 7)]
    }
    fn shows_beside(&self) -> Vec<PathBuf> {
        vec!["/shows/party".into()]
    }
    fn find_show(&self, _: &str) -> Result<FoundShow, String> {
        Err("no show".into())
    }
    fn open_show(&self, _: &Path) {}
    fn note(&self) -> Option<String> {
        None
    }
}

#[test]
fn folders_in_the_show_and_others() {
    // (started as `laterna gig`, from the folder of the shows)
    let scene = |id: &str, group: usize| Scene { id: id.into(), name: id.into(), group, file: PathBuf::new() };
    let group = |name: &str, folder: &str| Group { name: name.into(), folder: Path::new("gig").join(folder), auto_restart: None };
    let snapshot = Snapshot { groups: vec![group("Wall", "led/"), group("Titles", "lt")], scenes: Arc::new(vec![scene("led/a", 0), scene("led/b", 0), scene("lt/a", 1)]), ..Default::default() };
    let setup = show_setup(&snapshot, Path::new("gig"), &Disk, vec![], None);
    let folder = |name: &str, folder: &str, scenes: usize| SceneFolder { name: name.into(), folder: folder.into(), scenes };
    assert_eq!(setup.name, "gig");
    assert_eq!(setup.groups[1], folder("Titles", "lt", 1));
    assert_eq!((setup.groups[0].scenes, setup.unused), (2, vec![folder("old", "old", 7)]));
    assert_eq!((setup.shows[0].name.as_str(), setup.shows[0].folder.as_str()), ("party", "/shows/party"));
}
