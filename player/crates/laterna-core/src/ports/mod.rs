//! What a show needs from outside, as traits: scenes to sources (`SourceLoader`), frames to outputs (`OutputFactory`,
//! `Output`, `OutputError`), its state and configuration kept (`Store`, `ConfigStore`), output windows (`Windows`) and
//! their displays' refreshes (`DisplayRefreshes`).

mod output;
mod source_loader;
mod store;

pub use output::{join_retired, retire_on_thread, DisplayRefreshes, NoWindows, OpenRefreshes, Output, OutputError, OutputFactory, Windows};
pub use source_loader::SourceLoader;
pub use store::{ConfigStore, Store};
