//! An ME's outputs: those its routes name (DeckLink, Syphon, PNG), each with its feed, and the output window. One that
//! fails is closed (on a thread of its own: a card may take seconds) and listed as down; the others and the ME go on,
//! at the same frame rate, paced by the system clock when the card that failed was the one that clocked them. Down
//! outputs are opened again by themselves every few seconds (`reopen`), DeckLink cards on a thread; an ME's cards
//! start together (fill and key on the same frame). A new routing comes in two steps over all MEs (`apply_routes`).
//!
//! Here: `me_outputs` (`MeOutputs`), `out_surface` (the output window), `present`, `reroute` (a routing, a retry, a
//! card back), `reopen` (when to try again), `routing` (the two steps over all MEs).

mod me_outputs;
mod out_surface;
mod present;
mod reopen;
mod reroute;
mod routing;
#[cfg(test)]
mod tests;

pub use me_outputs::MeOutputs;
pub use out_surface::OutSurface;
pub use routing::{apply_routes, retry_outputs, RoutePhase};
