//! Beat and sound for the patches' values. One input for the whole show (device + channels, chosen by command;
//! patches that listen themselves get it too), one tempo, one attack and release. What listens to the input reports
//! here (`wanted`, `opened`, `heard`, `found`); `Beat` itself opens no device.
//!
//! - **Tempo**: found in the last 12 s of sound, once a second (`found`, `Tempo` of laterna-algo-audio-beat), with the one of the bar, or by TAP, which turns the detection off until "auto". ×2 / ÷2 and RESYNC (now is
//!   the one) correct either. Without a clear beat the last tempo goes on.
//! - **Levels**: bass, mid, high and all, 0..1 of the loudest of the last seconds, smoothed by attack and release.
//! - **`Follow`**: what a value follows: a curve over some beats, or a level, between two ends. Each running patch works
//!   out its values at its own frames, from the beat position (`Beat::now`).

mod beat;
mod follow;

pub use beat::{Beat, Now, Settings};
pub use follow::{chance, Curve, Each, Ends, Follow, Signal};
