//! The ports of output windows: `Windows` opens and moves them, `DisplayRefreshes` waits for the refreshes of the
//! display one is on.

use laterna_algo_frametime::FrameRate;

use crate::show::routing::output_window::{OutputWindow, WindowId};

/// Waits for a display's refreshes without GL (a swap that waits for them holds the lock every context of the share
/// group needs, on ANGLE).
pub trait DisplayRefreshes {
    /// Waits until `n` refreshes passed since the last wait; how many more than `n` came meanwhile (missed by a late
    /// frame). None: no refreshes come (the display sleeps).
    fn wait(&mut self, n: u64) -> Option<u64>;
}

/// Starts waiting for the refreshes of a display (by its system id; macOS: CGDirectDisplayID) on the calling thread,
/// the one that waits. None where that is not
/// possible.
pub type OpenRefreshes = fn(display: u32) -> Option<Box<dyn DisplayRefreshes>>;

/// What a window is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WindowUse {
    /// an ME's picture, for an audience: a display it fills is switched to a mode that fits
    Program,
    /// the multiview, for the operator: without a title bar, and its display keeps its mode
    Multiview,
}

/// A window as the show wants it.
#[derive(Clone, PartialEq, Debug)]
pub struct ShownWindow {
    pub window: OutputWindow,
    pub title: String,
    pub shows: WindowUse,
    /// the size of what it shows: the window's shape, and the mode a display it fills is switched to
    pub size: (i32, i32),
    pub frame_rate: FrameRate,
}

/// The show's windows, which live on the window system's thread: asked from here, they answer with
/// `InternalCommand::WindowClosed` (the operator closed one) and `InternalCommand::Displays`.
pub trait Windows: Send + Sync {
    /// The open windows from now on, all of them: new ones open, others move or close.
    fn show(&self, windows: Vec<ShownWindow>);
    /// The display of `window` to a refresh rate that fits `fps`.
    fn display_rate(&self, window: WindowId, fps: FrameRate);
    /// How often the display of `window` refreshes, Hz (0: the window is not open, or not known).
    fn refresh_hz(&self, window: WindowId) -> f64;
}

/// No windows (a show that runs without a screen).
pub struct NoWindows;

impl Windows for NoWindows {
    fn show(&self, _: Vec<ShownWindow>) {}
    fn display_rate(&self, _: WindowId, _: FrameRate) {}
    fn refresh_hz(&self, _: WindowId) -> f64 {
        0.0
    }
}
