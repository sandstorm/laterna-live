//! `ShowSeconds`: a moment on the show clock.

use std::ops::{Add, Sub};

/// A moment on the show clock, in seconds since its frame 0. How long something takes, or a place in a song or a timeline,
/// is plain `f64` seconds: a moment and seconds make a moment, two moments the seconds between them.
#[derive(Clone, Copy, PartialEq, PartialOrd, Default, Debug)]
pub struct ShowSeconds(pub f64);

impl ShowSeconds {
    pub fn as_f64(self) -> f64 {
        self.0
    }

    /// The earlier of the two.
    pub fn min(self, other: ShowSeconds) -> ShowSeconds {
        ShowSeconds(self.0.min(other.0))
    }
}

impl Add<f64> for ShowSeconds {
    type Output = ShowSeconds;

    fn add(self, seconds: f64) -> ShowSeconds {
        ShowSeconds(self.0 + seconds)
    }
}

impl Sub<f64> for ShowSeconds {
    type Output = ShowSeconds;

    fn sub(self, seconds: f64) -> ShowSeconds {
        ShowSeconds(self.0 - seconds)
    }
}

impl Sub for ShowSeconds {
    type Output = f64;

    fn sub(self, earlier: ShowSeconds) -> f64 {
        self.0 - earlier.0
    }
}
