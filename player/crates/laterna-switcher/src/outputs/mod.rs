//! What a thread sends out (`Outputs`: an ME its feeds, the multiview's thread the multiview): the outputs its routes
//! name (DeckLink, Syphon) and its windows (`windows`), each with its picture. One that fails is closed and listed as
//! down while the thread goes on at the same frame rate; down outputs are opened again by themselves (`retry`,
//! `reopen`). The switcher reaches these threads as `Presenter`s: a new routing comes in two steps over all of them
//! (`routing`: `apply_routes`), each carried out by `reroute`.

mod flash;
mod outputs;
mod present;
mod presented_window;
mod presenter;
mod reopen;
mod reroute;
mod retry;
mod routing;
mod sections;
#[cfg(test)]
mod tests;
mod windows;

pub use outputs::{Outputs, OutputPorts};
pub use presenter::{OutputsCmd, Presenter};
pub use routing::{apply_routes, retry_outputs};
#[cfg(test)]
pub(crate) use routing::RoutePhase;
pub use presented_window::{PresentedWindow, PresentedWindows};
