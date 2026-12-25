//! GL work outside the sources: the `mixer` (dissolves, keys, trims), the `multiview` picture, GPU timers
//! (`gpu_timer`), the outputs' test picture (`identify`).

mod gpu_timer;
pub mod identify;
pub mod mixer;
mod multiview;
mod multiview_panels;

pub use gpu_timer::GpuTimers;
pub use multiview::{rows_size, Multiview};
