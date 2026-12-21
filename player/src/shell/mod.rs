//! The window shell: the main thread of a running show. `Shell` (state.rs) waits for the window system, then runs
//! the show as `Live` (live/): the switcher and the parts the main thread keeps beside it, each with its own state:
//! the `Keyboard` (keyboard.rs, keys.rs: keys become `Command`s), the `OutputWindows` (output_windows/: the show's
//! windows, as the switcher wants them, on their displays), `Screenshots` and `Quit` (quit.rs: when the run ends, and why
//! it failed). run.rs runs winit's event loop (events.rs) or the headless loop.
//! Everything the show does is the switcher's; this is what must happen on the main thread.
//!
//! It draws nothing: each window's picture comes from the thread it belongs to (an ME, or the multiview's). Which windows
//! there are is the routing's (show.json "outputs", or `--fullscreen` / `--output-window`); O opens or closes an ME's
//! first one, F makes it full screen.
//! The terminal shows the log; Ctrl+C quits. `--headless` runs without windows (outputs: Syphon, DeckLink,
//! `--screenshots`), the main loop paced at the frame rate (`--fps`).

mod events;
mod keyboard;
mod keys;
mod live;
mod options;
mod output_windows;
mod quit;
mod run;
mod screenshots;
mod state;

pub use options::{Options, Start};
pub use run::run;

use state::Shell;
