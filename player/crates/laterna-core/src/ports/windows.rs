//! The ports of output windows: `Windows` opens and moves them, `DisplayRefreshes` waits for the refreshes of the
//! display one is on.

use laterna_algo_frametime::FrameRate;

use crate::api::command::{IdentifyRequest, WindowCommand, WindowPlace};
use crate::show::settings::AlwaysOnTop;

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

/// The MEs' output windows and the multiview window, which live on the window system's thread: asked from here, they
/// answer with `InternalCommand::WindowShown` and `InternalCommand::Displays` once they are done.
pub trait Windows: Send + Sync {
    /// ME `me`'s output window opened, hidden or moved (`WindowCommand`).
    fn window(&self, me: usize, w: WindowCommand);
    /// The multiview's window open at `place`, or hidden (the show goes on without it).
    fn multiview(&self, open: bool, place: WindowPlace);
    /// The multiview's window shows the test image for the next moment (None: the multiview again).
    fn identify_multiview(&self, asked: Option<IdentifyRequest>);
    /// The multiview's window stays above the others while it floats, or not.
    fn always_on_top(&self, on_top: AlwaysOnTop);
    /// The display of ME `me`'s output window to a refresh rate that fits `fps`.
    fn display_rate(&self, me: usize, fps: FrameRate);
    /// ME `me` runs at `frame_rate` from now on: the display its output window is fullscreen on follows.
    fn frame_rate(&self, me: usize, frame_rate: FrameRate);
    /// How often the display of ME `me`'s output window refreshes, Hz (0: no window, or not known).
    fn refresh_hz(&self, me: usize) -> f64;
}

/// No windows (a show that runs without a screen).
pub struct NoWindows;

impl Windows for NoWindows {
    fn window(&self, _: usize, _: WindowCommand) {}
    fn multiview(&self, _: bool, _: WindowPlace) {}
    fn identify_multiview(&self, _: Option<IdentifyRequest>) {}
    fn always_on_top(&self, _: AlwaysOnTop) {}
    fn display_rate(&self, _: usize, _: FrameRate) {}
    fn frame_rate(&self, _: usize, _: FrameRate) {}
    fn refresh_hz(&self, _: usize) -> f64 {
        0.0
    }
}
