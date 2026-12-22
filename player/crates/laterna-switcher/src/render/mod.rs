//! GL work outside the sources: the `mixer` (dissolves, keys, trims), the `multiview` picture, GPU timers
//! (`gpu_timer`), the outputs' test picture (`identify`).

pub mod gpu_timer;
pub mod identify;
pub mod mixer;
pub mod multiview;
mod multiview_panels;
