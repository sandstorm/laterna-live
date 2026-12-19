//! The centre of Laterna Live (ports and adapters). No file access, no sockets, no devices: those are adapters.
//!
//! - the show's data: `show_config` (what show.json says, checked), `catalog` (the scenes), `show_state` (what is
//!   kept between runs), `layers`, `route` (which output shows what);
//! - the ports: `output::Output` (the io crates), `store::Store` (laterna-store-folder);
//! - the way in and out for control surfaces: `command::Command` in, `snapshot::Snapshot` out, through a `handle::Handle`;
//! - the mixer (`mixer`).
//!
//! The switcher itself (today `live/` in the binary) moves here in a later step.

pub mod catalog;
pub mod command;
pub mod content_loader;
pub mod handle;
pub mod layers;
pub mod mixer;
pub mod output;
pub mod route;
pub mod show_config;
pub mod show_state;
pub mod snapshot;
pub mod store;
