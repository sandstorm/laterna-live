//! Tempo and bar from sound. No device, no thread of its own, no clock: every time is an argument.
//!
//! - **`Net`**: the tempo and the beat in the last seconds of sound (`MEMORY`), by the small "Beat This!" network
//!   (models/README.md): an `Estimate`.
//! - **`Tempo`**: the beat that goes on (`Grid`: its position at a time), from estimates (`heard`), TAP, a typed tempo,
//!   ×2 / ÷2 and RESYNC (now is the one). Without a clear beat the last tempo goes on.

mod estimate;
mod grid;
mod fit;
mod net;
mod tempo;

pub use estimate::Estimate;
pub use grid::Grid;
pub use net::Net;
pub use tempo::Tempo;

/// seconds of sound the tempo is looked for in
pub const MEMORY: f64 = 12.0;

#[cfg(test)]
mod tests;
