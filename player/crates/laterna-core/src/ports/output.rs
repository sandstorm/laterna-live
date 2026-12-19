//! The ports where finished frames go. An `Output` gets a framebuffer of its context after each frame (an ME's feed it
//! is routed to; GL rows bottom-up): GPU outputs copy it on the GPU, the rest read pixels back. An `OutputFactory`
//! opens the outputs of routes; `OutputError` says what may be done about one that fails. `DisplayRefreshes` waits
//! for an output window's display; `Windows` opens and moves the output windows.

use laterna_base_gl::{OffscreenGlContext, GLuint};
use laterna_algo_frametime::Rate;

use crate::api::command::WindowCommand;
use crate::show::route::Route;

/// What went wrong with an output, and so what the ME does about it.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum OutputError {
    /// The device or place is not there now (in use, unplugged, a card that stopped taking frames): the output is
    /// closed and tried again after a wait, longer each time it fails again soon after it opened.
    #[error("{0}")]
    Retry(String),
    /// What the output made for itself broke (a GL object, a shared surface), the device is fine: closed and opened
    /// again at the next frame.
    #[error("{0}")]
    Reopen(String),
    /// It cannot work as asked (not built in, a frame size the device does not take): closed and not tried again
    /// until the routing names it anew.
    #[error("{0}")]
    GiveUp(String),
}

impl OutputError {
    /// Tried again by itself.
    pub fn retried(&self) -> bool {
        !matches!(self, OutputError::GiveUp(_))
    }
}

/// Most failures are of a device that may come back.
impl From<String> for OutputError {
    fn from(e: String) -> OutputError {
        OutputError::Retry(e)
    }
}

pub trait Output {
    /// Sends the frame in framebuffer `src` (of `gl`'s context, `gl`'s size); `index` counts frames from 1.
    fn present(&mut self, gl: &OffscreenGlContext, src: GLuint, index: u64) -> Result<(), OutputError>;
    /// Releases GL resources; called once while the context is still current.
    fn close(&mut self, _gl: &OffscreenGlContext) {}
    /// Lets go of an output that failed, after `close`, without making the caller wait (a card can take seconds to
    /// stop: see `retire_on_thread`).
    fn retire(self: Box<Self>) {}
    /// Outputs with their own clock (DeckLink) pace the render loop: present() blocks at this rate.
    fn frame_rate(&self) -> Option<Rate> {
        None
    }
    /// Outputs that need a fixed frame size (a DeckLink video mode).
    fn size(&self) -> Option<(i32, i32)> {
        None
    }
}

/// Opens the outputs of routes (none of them a window), in their order. The DeckLink outputs of one call start on the
/// same frame.
pub trait OutputFactory: Send + Sync {
    fn open(&self, routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError>;
}

impl<F: Fn(&[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> + Send + Sync> OutputFactory for F {
    fn open(&self, routes: &[Route]) -> Result<Vec<Box<dyn Output>>, OutputError> {
        self(routes)
    }
}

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
/// answer with `OutputCommand::WindowShown` and `OutputCommand::Displays` once they are done.
pub trait Windows: Send + Sync {
    /// ME `me`'s output window opened, hidden or moved (`WindowCommand`).
    fn window(&self, me: usize, w: WindowCommand);
    /// The multiview window floats above the others, or not.
    fn on_top(&self, on: bool);
    /// The display of ME `me`'s output window to a refresh rate that fits `fps`.
    fn display_rate(&self, me: usize, fps: Rate);
    /// ME `me` runs at `fps` from now on: the display its output window is fullscreen on follows.
    fn fps(&self, me: usize, fps: Rate);
    /// How often the display of ME `me`'s output window refreshes, Hz (0: no window, or not known).
    fn refresh_hz(&self, me: usize) -> f64;
}

/// No windows (a show that runs without a screen).
pub struct NoWindows;

impl Windows for NoWindows {
    fn window(&self, _: usize, _: WindowCommand) {}
    fn on_top(&self, _: bool) {}
    fn display_rate(&self, _: usize, _: Rate) {}
    fn fps(&self, _: usize, _: Rate) {}
    fn refresh_hz(&self, _: usize) -> f64 {
        0.0
    }
}

/// Threads closing failed outputs.
static RETIRING: parking_lot::Mutex<Vec<std::thread::JoinHandle<()>>> = parking_lot::Mutex::new(Vec::new());

/// Drops `o` on a thread of its own.
pub fn retire_on_thread<T: Send + 'static>(o: T) {
    if let Ok(t) = std::thread::Builder::new().name("close output".into()).spawn(move || drop(o)) {
        let mut all = RETIRING.lock();
        all.retain(|t| !t.is_finished());
        all.push(t);
    }
}

/// Waits for the failed outputs still closing (before a card is opened, and at the end). Several threads may wait at once.
pub fn join_retired() {
    loop {
        {
            let mut all = RETIRING.lock();
            all.retain(|t| !t.is_finished());
            if all.is_empty() {
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn opening_waits_for_what_still_closes() {
        static CLOSED: AtomicBool = AtomicBool::new(false);
        struct Slow;
        impl Drop for Slow {
            fn drop(&mut self) {
                std::thread::sleep(std::time::Duration::from_millis(150));
                CLOSED.store(true, Ordering::Relaxed);
            }
        }
        retire_on_thread(Slow);
        let waits: Vec<_> = (0..2).map(|_| std::thread::spawn(|| { join_retired(); CLOSED.load(Ordering::Relaxed) })).collect();
        assert!(waits.into_iter().all(|t| t.join().unwrap()), "both that wait");
    }
}
