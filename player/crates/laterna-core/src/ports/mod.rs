//! What a show needs from outside, as traits: scenes to sources (`SourceLoader`), frames to outputs (`OutputFactory`,
//! `Output`, `OutputError`; a failed one closed by `retire_on_thread`), what Setup has rendered (`RenderJobs`), its state and configuration kept (`Store`,
//! `TimelineStore`, `ConfigStore`), output windows (`Windows`) and their displays' refreshes (`DisplayRefreshes`).

mod output;
mod render_jobs;
mod retire;
mod source_loader;
mod store;
mod windows;

pub use output::{Output, OutputError, OutputFactory};
pub use render_jobs::RenderJobs;
pub use retire::{join_retired, retire_on_thread};
pub use source_loader::{SourceKind, SourceLoader};
pub use store::{ConfigStore, Store, TimelineStore};
pub use windows::{DisplayRefreshes, NoWindows, OpenRefreshes, ShownWindow, WindowUse, Windows};
