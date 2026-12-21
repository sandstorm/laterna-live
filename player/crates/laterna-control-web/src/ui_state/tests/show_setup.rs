//! Setup's screen "Show": the folders of scenes in the show and those that are not.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::catalog::Scene;
use laterna_core::show::config::Group;
use laterna_core::show::state::{ShowState, SongFolders};

use crate::show_folder::{FoundShow, ShowFiles, ShowFolder};
use crate::ui_state::show_setup::{show_setup, SceneFolder};
use crate::ui_state::song_folders;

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
    fn find_song_folder(&self, _: &str) -> Option<PathBuf> {
        None
    }
    fn sound_files(&self, folder: &Path) -> Option<Vec<String>> {
        folder.ends_with("set").then(|| vec!["late/a.mp3".into()])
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
fn linked_folders_of_songs() {
    let song = serde_json::json!({"version": 1, "songs": [{"id": 1, "file": "set/late/a.mp3", "start": 0.0, "length": 9.0, "grid": {"bpm": 120.0, "first": 0.0}}]});
    let timeline = Arc::new(laterna_core::show::timeline::Timeline::from_json(&song).unwrap());
    let view = laterna_core::api::timeline_view::TimelineView { scene: "led/show".into(), timeline, revision: 0, refused: 0, playing: false, fading_out: false, position: 0.0, on_air: false, locked: false, error: None };
    let folders = SongFolders::default().with("/music/set".into()).unwrap().with("/usb/gone".into()).unwrap();
    let scenes = Arc::new(vec![Scene { id: "led/show".into(), name: "Evening".into(), group: 0, file: PathBuf::new() }]);
    let snapshot = Snapshot { scenes, timelines: vec![view], state: Arc::new(ShowState::default().with_song_folders(folders)), ..Default::default() };
    assert_eq!(serde_json::to_value(song_folders(&snapshot, &Disk)).unwrap(), serde_json::json!([
        {"name": "set", "path": "/music/set", "files": ["late/a.mp3"], "used": ["Evening"]},
        {"name": "gone", "path": "/usb/gone", "files": null, "used": []},
    ]));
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
