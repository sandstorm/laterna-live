//! The switcher: a show's MEs, its clock and the one loop that carries out every `Command` and publishes the
//! `Snapshot`. `Switcher::start` starts them; control surfaces hold a `Handle`; dropping the `Switcher` ends it all,
//! the outputs closed and the state written.
//!
//! The loop (`desk`) runs on a thread of its own: it waits for commands (`commands`, `outputs`, `mes`), and publishes
//! the snapshot after each batch, at least every PUBLISH (`publish`). It also keeps what was on air in the state,
//! reloads shader folders that changed, and runs a measuring run (`measure`). Routings and the DeckLink setup wait
//! for every ME, so they run on threads of their own (`routing`, `setup`) and keep their answers for the next
//! snapshot (`desk::record`). Windows are another thread's (`Windows`
//! port): it is asked, and answers with commands. The `watchdog` says when the MEs, the loop or the window side stop.

mod commands;
mod config;
mod desk;
pub mod measure;
mod mes;
mod outputs;
mod publish;
mod routing;
pub mod setup;
mod switcher;
mod watchdog;
#[cfg(test)]
mod tests;

pub use config::{Config, Ending, MeInfo, Ports};
pub use setup::Wizard;
pub use switcher::Switcher;
