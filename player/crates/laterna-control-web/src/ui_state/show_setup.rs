//! What Setup's screen "Show" shows beside the frame rate: the show's files, its folders of scenes, the other shows, and
//! how a tablet gets here.

use std::path::{Path, PathBuf};

use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::config::MeName;
use serde::Serialize;
use ts_rs::TS;

use crate::show_folder::{FoundShow, ShowFolder};

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShowSetup {
    /// the show's name: its folder's
    pub name: String,
    pub folder: String,
    /// show.json; null: a plain folder of scenes, where nothing can be saved
    pub config_file: Option<String>,
    pub state_file: String,
    pub log_file: Option<String>,
    /// why the last change was taken back
    pub note: Option<String>,
    pub groups: Vec<SceneFolder>,
    /// folders with scenes that are not in the show
    pub unused: Vec<SceneFolder>,
    /// the other shows beside this one
    pub shows: Vec<ShowPlace>,
    /// the page's addresses for another device, the best first; empty: only this computer reaches it
    pub addresses: Vec<String>,
    /// the first of them as a QR code (SVG)
    pub qr_code: Option<String>,
}

/// A folder of scenes.
#[derive(Serialize, TS)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct SceneFolder {
    /// what its scenes are called together
    pub name: String,
    /// relative to the show's
    pub folder: String,
    pub scenes: usize,
}

#[derive(Serialize, TS)]
pub struct ShowPlace {
    pub name: String,
    pub folder: String,
}

/// POST /api/show/find: a show that can be opened, or why not.
#[derive(Serialize, TS)]
pub struct FindShowReply {
    pub show: Option<FoundShowView>,
    pub error: Option<String>,
}

#[derive(Serialize, TS)]
pub struct FoundShowView {
    pub name: String,
    pub folder: String,
    pub mes: Vec<MeName>,
    pub scenes: usize,
}

/// `root`: the show's folder as the show was started with it (it may be relative; the groups' folders are in it).
pub fn show_setup(snapshot: &Snapshot, root: &Path, place: &dyn ShowFolder, addresses: Vec<String>, qr_code: Option<String>) -> ShowSetup {
    let files = place.files();
    let text = |path: &PathBuf| path.display().to_string();
    let groups = groups(snapshot, root);
    let unused = place.folders_with_scenes().into_iter().filter(|(folder, _)| !groups.iter().any(|group| Path::new(&group.folder) == Path::new(folder)));
    ShowSetup {
        name: name_of(&files.folder),
        folder: text(&files.folder),
        config_file: files.config.as_ref().map(text),
        state_file: text(&files.state),
        log_file: files.log.as_ref().map(text),
        note: place.note(),
        unused: unused.map(|(folder, scenes)| SceneFolder { name: folder.clone(), folder, scenes }).collect(),
        groups,
        shows: place.shows_beside().iter().map(|folder| ShowPlace { name: name_of(folder), folder: text(folder) }).collect(),
        addresses,
        qr_code,
    }
}

pub fn found_show(found: Result<FoundShow, String>) -> FindShowReply {
    match found {
        Ok(show) => FindShowReply { show: Some(FoundShowView { name: name_of(&show.folder), folder: show.folder.display().to_string(), mes: show.mes, scenes: show.scenes }), error: None },
        Err(error) => FindShowReply { show: None, error: Some(error) },
    }
}

fn groups(snapshot: &Snapshot, root: &Path) -> Vec<SceneFolder> {
    let folder = |(at, group): (usize, &laterna_core::show::config::Group)| SceneFolder {
        name: group.name.clone(),
        folder: group.folder.strip_prefix(root).unwrap_or(&group.folder).display().to_string(),
        scenes: snapshot.scenes.iter().filter(|scene| scene.group == at).count(),
    };
    snapshot.groups.iter().enumerate().map(folder).collect()
}

fn name_of(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}
