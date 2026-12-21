//! The multiview on its own thread, with its own GL context and its own outputs: `MultiviewHandle` is what the switcher
//! holds of it. At every tick of the show clock it draws `render::multiview` from the MEs' frame rings and the newest
//! snapshot and sends it to every output routed to it, as an ME does with its feeds (`crate::outputs`). It never paces
//! the show; when it fails, the MEs go on.

mod handle;
mod thread;

pub use handle::{start, Captured, MultiviewHandle, MultiviewSettings};
pub(crate) use handle::Cmd;
