//! The switcher: a show's MEs, its clock and the one loop (`desk`) that carries out every `Command` and publishes the
//! `Snapshot` (`publish`). `Switcher::start` starts them; dropping it ends it all. Routings and the DeckLink setup
//! wait for every presenting thread, so they run on threads of their own (`routing`, `setup`) and leave their answers for the next
//! snapshot. The `watchdog` says when the MEs, the loop or the window side stop.

mod automix;
mod commands;
mod config;
mod desk;
mod groups;
mod linked;
pub mod measure;
mod me_slot;
mod mes;
mod operator;
mod reported;
mod output_commands;
mod publish;
mod routing;
pub mod setup;
mod show_clock;
mod song_finder;
mod switcher;
mod watchdog;
mod windows;
#[cfg(test)]
mod outputs_tests;
#[cfg(test)]
mod tests;

pub use config::{Config, Ending, MeInfo, Ports};
pub use setup::Wizard;
pub use switcher::Switcher;
