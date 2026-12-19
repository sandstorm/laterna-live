//! The centre of Laterna Live (ports and adapters): the show's data and the switcher that plays it. No file access, no
//! sockets, no devices: those come in through the ports.
//!
//! - the show's data: `show_config` (what show.json says, checked), `catalog` (the scenes), `show_state` (what is
//!   kept between runs), `layers`, `route` (which output shows what);
//! - the ports: `content_loader::ContentLoader` (scenes to `Content`), `output::Output` and `output::OutputFactory`
//!   (where frames go), `output::DisplayRefreshes` (an output window's display), `store::Store` (the show's state kept);
//! - the switcher: `show::Show` (the show while it runs: `state`, `sources`, `controls`, `costs`, `beat`), `clock`
//!   (the show clock), `source` (a scene rendering on its own thread, `frame_ring`), `me` (an ME's thread: program,
//!   keys, feeds, outputs), `mixer`;
//! - the way in and out for control surfaces: `command::Command` in, `snapshot::Snapshot` out, through a `handle::Handle`.

pub mod beat;
pub mod catalog;
pub mod clock;
pub mod command;
pub mod content_loader;
pub mod controls;
pub mod costs;
pub mod frame_ring;
pub mod gpu_timer;
pub mod handle;
pub mod hue;
pub mod identify;
pub mod layers;
pub mod me;
pub mod mixer;
pub mod multiview;
pub mod output;
pub mod reopen;
pub mod route;
pub mod show;
pub mod show_config;
pub mod show_state;
pub mod snapshot;
pub mod source;
pub mod sources;
pub mod state;
pub mod store;
pub mod switcher;
pub mod testing;
pub mod timing;
