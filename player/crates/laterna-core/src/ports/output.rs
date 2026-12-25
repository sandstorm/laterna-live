//! The ports where finished frames go. An `Output` gets a `Picture` after each frame (what its route shows, an area of a
//! framebuffer of its context; GL rows bottom-up): GPU outputs copy it on the GPU, the rest read pixels back. An `OutputFactory`
//! opens the outputs of routes; `OutputError` says what may be done about one that fails.

use laterna_algo_frametime::FrameRate;
use laterna_base_gl::{OffscreenGlContext, Picture};

use crate::show::routing::route::Route;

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
    /// Sends `picture` (of `gl`'s context), scaled to the output's size if it has one; `index` counts frames from 1.
    fn present(&mut self, gl: &OffscreenGlContext, picture: &Picture, index: u64) -> Result<(), OutputError>;
    /// Releases GL resources; called once while the context is still current.
    fn close(&mut self, _gl: &OffscreenGlContext) {}
    /// Lets go of an output that failed, after `close`, without making the caller wait (a card can take seconds to
    /// stop: see `retire_on_thread`).
    fn retire(self: Box<Self>) {}
    /// Outputs with their own clock (DeckLink) pace the render loop: present() blocks at this rate.
    fn frame_rate(&self) -> Option<FrameRate> {
        None
    }
    /// Outputs that send one frame size (a DeckLink video mode).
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
