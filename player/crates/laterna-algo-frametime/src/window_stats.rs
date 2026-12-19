//! Frame statistics over a time window whose length the caller chooses.

use std::time::Duration;

use crate::{Times, STAGES};

/// Frame statistics over a time window. The caller chooses its length (e.g. one second) and
/// fills in `fps` for it.
#[derive(Clone, Copy, Default, Debug)]
pub struct TimeWindowStats {
    pub fps: f32,
    /// frames later than 1.5 periods
    pub late: u32,
    /// the longest frame interval
    pub longest: Duration,
    /// per stage, the mean per frame
    pub mean: Times,
    /// the stages of the frame with the most work
    pub worst: Times,
    /// GPU time per stage (mean of the results that came in; None: not measured)
    pub gpu: [Option<Duration>; STAGES],
}
