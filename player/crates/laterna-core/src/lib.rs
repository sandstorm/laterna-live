//! A live show of scenes as data, the way to operate it, and the ports it is played through (ports and adapters):
//! no threads of its own, no GL calls, no files, sockets or devices.
//!
//! - `show`: what a show is (`config::ShowConfig`, `catalog::Catalog` of `Scene`s, `state::ShowState` and its owner
//!   `state::State`, `banks`, `route`, `hue`, `costs`);
//! - `api`: `command::Command` in, `snapshot::Snapshot` out (with the answers to commands that have one: `answer`;
//!   the DeckLink setup: `wizard`), through a `handle::Handle`;
//! - `ports`: what the show needs from outside (`SourceLoader`, `Output` and `OutputFactory`, `Store`, `ConfigStore`,
//!   `Windows`, `DisplayRefreshes`);
//! - `testing`: a `Store` and a `ConfigStore` in memory, the log kept for a test.

pub mod api;
pub mod ports;
pub mod show;
pub mod testing;

pub use laterna_algo_frametime::Rate;
