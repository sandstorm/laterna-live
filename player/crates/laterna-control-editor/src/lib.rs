//! The cables editor on the show's patches: cables' own editor UI (cables_ui, built into .deps/editor) in the
//! browser, this crate as its file backend. `Backend::handle` answers its routes (routes.rs): files, the op catalog
//! (ops/), and the TalkerAPI commands (talker.rs) that read and save patch.json (patch_file.rs). A save sends
//! `InternalCommand::SceneSaved`; a value edited in the editor is sent as `InternalCommand::Live` at once.

mod assets;
mod backend;
mod base64;
mod deps;
mod http;
mod op_positions;
pub mod ops;
mod pages;
mod patch_file;
mod patches;
mod routes;
mod settings;
mod talker;
#[cfg(test)]
mod tests;

pub use backend::Backend;
pub use deps::EditorDeps;
