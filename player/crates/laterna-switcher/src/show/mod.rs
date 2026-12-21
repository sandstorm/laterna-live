//! The show while it runs: `Show` holds its parts (the catalog, the state, the running sources, the costs, the
//! control values in `controls`, the `beat`, the `timelines` and the `music` player as they play, the `songs` of both), `MeParts` what an ME gets of them.

pub mod beat;
pub mod controls;
pub mod music;
mod show;
pub mod songs;
pub mod timelines;

pub use show::{MeParts, Show};
