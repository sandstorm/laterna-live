//! A show as a folder: `show.json` read, checked and partly written back (`ShowJson`), the scenes found in the group
//! folders (`scan`), what else there is to choose (`shows_beside`, `folders_with_scenes`), the show's state kept in `<show>/state.json` (`FolderStore`), its timelines in
//! `<group>/<name>/timeline.json` (`FolderTimelines`). The only place that knows these
//! file names; every file is written whole (`write_json`), so no reader ever sees half of one.

mod delayed_writer;
mod folder_store;
mod folder_timelines;
mod scan;
mod show_files;
mod show_json;
mod sound_files;
mod state_file;
mod write_json;

pub use folder_store::FolderStore;
pub use folder_timelines::FolderTimelines;
pub use scan::scan;
pub use show_files::{config_file, folders_with_scenes, shows_beside, state_file};
pub use show_json::ShowJson;
pub use sound_files::sound_files;
pub use write_json::write_json;
