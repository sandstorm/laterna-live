//! The window shell: the main thread of a running show. `Shell` (state.rs) waits for the window system, then runs
//! the show as `Live` (live/): the switcher and the parts the main thread keeps beside it, each with its own state:
//! the `Keyboard` (keyboard.rs, keys.rs: keys become `Command`s), the `OutputWindows` (output_windows/: the ME output
//! windows the switcher requests, on their displays), the `MultiviewWindow` (multiview_window.rs) and `Quit`
//! (quit.rs: when the run ends, and why it failed). run.rs runs winit's event loop (events.rs) or the headless loop.
//! Everything the show does is the switcher's; this is what must happen on the main thread.
//!
//! On the show machine there is the multiview window (one row per ME: PVW left with a green tally, PGM right with a
//! red one, the active ME marked yellow on the left) and, per ME, an output window (O opens / hides it, F makes it
//! fullscreen on the display it is on; show.json `window` or `--fullscreen` / `--output-window` open it at start).
//! The terminal shows the log; Ctrl+C quits. `--headless` runs without windows (outputs: Syphon, DeckLink,
//! `--screenshots`), the main loop paced at the frame rate (`--fps`).

mod events;
mod keyboard;
mod keys;
mod live;
mod multiview_window;
mod options;
mod output_windows;
mod quit;
mod run;
mod state;

pub use options::{Options, Start};
pub use run::run;

use state::Shell;
