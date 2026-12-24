//! What a hardware control surface shows of itself, for the pages.

use crate::show::config::MeName;
use crate::show::ids::{BankId, SceneId};

/// What a hardware control surface (the APC) shows: its device, the ME and bank it is on, the SEL scene, its faders.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SurfaceView {
    /// the connected device's port (None: none is connected)
    pub device: Option<String>,
    pub me: MeName,
    pub bank: BankId,
    /// the column of the bank (0..) and the slider of the SEL scene its first pads and fader have: 8 while Shift is held
    #[serde(rename = "firstColumn")]
    #[cfg_attr(feature = "ts", ts(rename = "firstColumn"))]
    pub first_column: u8,
    /// the SEL scene
    pub selected: Option<SceneId>,
    /// faders 1..9 (the last one the ME's brightness)
    pub faders: Vec<FaderView>,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct FaderView {
    pub label: String,
    /// the value it moves, 0..1 of its range
    pub value: f64,
    /// where the hardware fader is, 0..1 (None: not moved since it connected)
    pub hardware: Option<f64>,
    /// it moves the value (it reached it once)
    pub picked_up: bool,
}

impl FaderView {
    /// Where the fader is while it does not have its value yet.
    pub fn waits(&self) -> Option<f64> {
        self.hardware.filter(|_| !self.picked_up)
    }
}
