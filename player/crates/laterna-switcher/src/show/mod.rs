//! The show while it runs: `Show` holds its parts (the catalog, the state, the running sources, the costs, the
//! control values in `controls`, and of `playing` the beat, the timelines, the music player and the songs of both), `MeParts` what an ME gets of them.

pub mod controls;
mod show;

pub use show::{MeParts, Show};
