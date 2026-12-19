//! A source's cost: time per rendered frame and frames per second.

use std::time::Duration;

/// A source's cost over the last second: time per rendered frame and frames rendered per second.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Cost {
    /// from the start of a frame to its end (the mean)
    pub mean: Duration,
    /// of that, what its thread computed (the rest it waited: locks in the graphics driver, files)
    pub cpu: Duration,
    /// the longest frame
    pub max: Duration,
    /// waiting for the GPU turn before rendering (serialized GL)
    pub turn: Duration,
    pub fps: f32,
    /// GPU time per rendered frame (None: not measured)
    pub gpu: Option<Duration>,
}

impl Cost {
    /// Most of a frame's time is waiting, not work.
    pub fn waits(&self) -> bool {
        self.cpu < self.mean / 2
    }
}
