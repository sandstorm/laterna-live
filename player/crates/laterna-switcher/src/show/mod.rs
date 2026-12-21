//! The show while it runs: `Show` holds its parts (the catalog, the state, the running sources, the costs, the
//! control values in `controls`, the `beat`, the `timelines` as they play, their `songs`), `MeParts` what an ME gets of them.

pub mod beat;
pub mod controls;
mod show;
pub mod songs;
pub mod timelines;

pub use show::{MeParts, Show};
