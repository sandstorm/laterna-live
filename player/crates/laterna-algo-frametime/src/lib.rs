//! Frame time: frame rates as fractions and moments as frame numbers (`FrameRate`, `FrameTime`), the show's frames kept
//! with the wall clock (`Steady`), the stages of a frame and their statistics over a time window (`Stage`, `Times`,
//! `TimeWindowStats`), why and how often pictures dropped (`Drops`), how full each part of a frame is (`Load`), a
//! source's cost (`Cost`), and when to swap a window whose queue is full (`SwapDelay`). No clock of its own: every
//! time is an argument.

mod cost;
mod drops;
mod load;
mod frame_rate;
mod stage;
mod steady;
mod swap_delay;
mod window_stats;

pub use cost::Cost;
pub use drops::Drops;
pub use load::Load;
pub use frame_rate::{FrameTime, FrameRate};
pub use stage::{describe, Stage, Times, STAGES};
pub use steady::Steady;
pub use swap_delay::SwapDelay;
pub use window_stats::TimeWindowStats;
