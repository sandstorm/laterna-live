//! The op catalog the editor needs, read from the pinned cables checkout (`.deps/cables/src/ops/base`): op docs
//! (doc.rs: what cables' doc_util builds from `<op>.json` + `<op>.md`) and op code wrapped the way cables' build
//! does (code.rs: `Ops.X.Y = class extends CABLES.Op {...}` + its `CABLES.OPS` entry, as
//! conformance/lib/opbuilder.ts does for the reference page).

mod catalog;
mod code;
mod doc;
mod names;

pub use catalog::OpCatalog;
pub use names::{name_without_version, version_of};
