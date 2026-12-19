//! Frame time, values in and values out: animation time that advances evenly from uneven frame moments (`Steady`),
//! the stages of a frame and their statistics over a time window (`Stage`, `Times`, `TimeWindowStats`), why and
//! how often pictures dropped (`Drops`), how full each part of a frame is (`Load`), a source's cost (`Cost`), and
//! when to swap a window whose queue is full (`SwapDelay`). No clock of its own: every time is an argument.

mod steady;
mod swap_delay;
mod timing;

pub use steady::Steady;
pub use swap_delay::SwapDelay;
pub use timing::{describe, Cost, Drops, Load, Stage, TimeWindowStats, Times, STAGES};
