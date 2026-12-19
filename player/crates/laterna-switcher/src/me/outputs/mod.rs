//! An ME's outputs (`MeOutputs`): those its routes name (DeckLink, Syphon, PNG), each with its feed, and the output
//! window (`out_surface`). One that fails is closed and listed as down while the ME goes on at the same frame rate;
//! down outputs are opened again by themselves (`retry`, `reopen`). A new routing comes in two steps over all MEs
//! (`routing`: `apply_routes`), each carried out by `reroute`.

mod me_outputs;
mod out_surface;
mod present;
mod reopen;
mod reroute;
mod retry;
mod routing;
#[cfg(test)]
mod tests;

pub use me_outputs::MeOutputs;
pub use out_surface::OutSurface;
pub use routing::{apply_routes, retry_outputs, RoutePhase};
