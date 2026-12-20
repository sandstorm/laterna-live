//! The shows in the repository read as they are: their show.json and state.json.

use std::path::{Path, PathBuf};

use laterna_core::ports::ConfigStore;
use laterna_core::show::state::ShowState;
use laterna_store_folder::ShowJson;

fn show_dirs() -> Vec<PathBuf> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut dirs = vec![repo.join("tutorial/show")];
    for entry in std::fs::read_dir(repo.join("shows")).unwrap() {
        dirs.push(entry.unwrap().path());
    }
    dirs
}

#[test]
fn every_show_json_reads() {
    for dir in show_dirs().into_iter().filter(|d| d.join("show.json").is_file()) {
        if let Err(e) = ShowJson::new(&dir).read() {
            panic!("{}: {}", dir.display(), e);
        }
    }
}

#[test]
fn every_state_json_reads() {
    for file in show_dirs().into_iter().map(|d| d.join("state.json")).filter(|f| f.is_file()) {
        let json = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        if let Err(e) = ShowState::from_json(&json) {
            panic!("{}: {}", file.display(), e);
        }
    }
}
