//! The snapshot as the UI reads it, as typed values that serialize to its JSON (and are its TypeScript types, see
//! `typescript.rs`): the show's state (`operate::UiState`; it goes to a page in `parts`) with its MEs
//! (`me::Me`) and timelines (`timeline`: what is in one: GET /api/timeline) and their songs (`sound`), the music player (`music`), Setup's (`setup::Outputs`: GET /api/outputs) and the DeckLink setup (`setup::WizardState`), the show's files and folders (`show_setup`: GET /api/show).

mod health;
mod me;
mod music;
mod operate;
mod parts;
mod setup;
mod show_setup;
mod song_folders;
mod sound;
mod timeline;
#[cfg(test)]
mod tests;

use std::time::Duration;

pub use me::Me;
pub use operate::{state, Extra, UiState};
pub use parts::{StateJson, StateParts};
pub use setup::{outputs, wizard, Device, Outputs, WizardState};
pub use show_setup::{found_show, show_setup, FindShowReply, ShowSetup};
pub use song_folders::{song_folders, SongFolder};
pub use sound::{song_facts, song_owner};
pub use timeline::{timeline_content, TimelineContent};

/// Milliseconds, as the pages show times.
fn ms(d: Duration) -> f64 {
    d.as_nanos() as f64 / 1e6
}
