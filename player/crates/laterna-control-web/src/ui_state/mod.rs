//! The snapshot as the UI reads it, as typed values that serialize to its JSON (and are its TypeScript types, see
//! `typescript.rs`): Operate's state (`operate::UiState`: GET /api/state, pushed on the socket) with its MEs
//! (`me::Me`) and timelines (`timeline`: what is in one: GET /api/timeline), Setup's (`setup::Outputs`: GET /api/outputs) and the DeckLink setup (`setup::WizardState`).

mod health;
mod me;
mod operate;
mod setup;
mod timeline;
#[cfg(test)]
mod tests;

use std::time::Duration;

pub use me::Me;
pub use operate::{state, Extra, UiState};
pub use setup::{outputs, wizard, Device, Outputs, WizardState};
pub use timeline::{timeline_content, TimelineContent};

/// Milliseconds, as the pages show times.
fn ms(d: Duration) -> f64 {
    d.as_nanos() as f64 / 1e6
}
