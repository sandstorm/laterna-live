//! The window shell: the main thread of a running show. It opens the multiview window and the GL context the MEs share
//! their frames with, starts laterna-switcher's `Switcher` and the control surfaces (start.rs), then runs winit's
//! event loop (run.rs, events.rs): keys become `Command`s (keys.rs), the switcher's window asks are carried out
//! (window_asks.rs, output_window.rs), and the multiview is drawn and shown (multiview.rs). Everything the show does
//! is the switcher's; this is what must happen on the main thread.

mod display_fit;
mod events;
mod keys;
mod me_windows;
mod multiview;
mod options;
mod output_window;
mod run;
mod start;
mod state;
mod step;
mod window_asks;
mod window_port;

pub use keys::parse_script;
pub use options::{Options, Start};
pub use run::run;

use state::Shell;
