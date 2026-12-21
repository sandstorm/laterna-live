//! The display an output window is on: its mode (size, refresh rate, scaling) against the show's, and macOS's power
//! saving while a show runs.
//!
//! When an output goes fullscreen, its display is switched to the show's mode (1920 x 1080 without scaling, at the
//! show's frame rate) if it has one, and back when the output closes; macOS puts it back itself when the process ends.
//! The main display and a laptop's own are never switched: the operator works there. Linux: nothing here does anything.

#[cfg(target_os = "macos")]
mod awake;
#[cfg(target_os = "macos")]
mod link;
#[cfg(target_os = "macos")]
mod mac_modes;
mod mode;

#[cfg(target_os = "macos")]
pub use awake::stay_awake;
#[cfg(target_os = "macos")]
pub use mac_modes::{check, current, set_rate, switch, would_switch, Switched};
pub use mode::wanted_size;

#[cfg(not(target_os = "macos"))]
pub fn stay_awake() {}

/// How to wait for a display's refreshes, where that is possible (macOS: a display link).
pub fn refresh_waiter() -> Option<laterna_core::ports::OpenRefreshes> {
    #[cfg(target_os = "macos")]
    return Some(link::open_refreshes);
    #[cfg(not(target_os = "macos"))]
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests;
