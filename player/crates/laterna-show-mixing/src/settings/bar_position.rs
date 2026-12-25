//! `BarPosition`: where the transition bar (the T-bar: the APC's last fader, the page's) stands.

use serde::{Deserialize, Serialize};

/// 0 ..= 1, the bar's travel; anything else is clamped, NaN is 0. As JSON: the number.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default, Serialize, Deserialize)]
#[serde(from = "f64", into = "f64")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(as = "f64"))]
pub struct BarPosition(f64);

impl BarPosition {
    pub const START: BarPosition = BarPosition(0.0);
    pub const END: BarPosition = BarPosition(1.0);

    pub fn new(value: f64) -> BarPosition {
        BarPosition(if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) })
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

impl From<f64> for BarPosition {
    fn from(value: f64) -> BarPosition {
        BarPosition::new(value)
    }
}

impl From<BarPosition> for f64 {
    fn from(position: BarPosition) -> f64 {
        position.0
    }
}
