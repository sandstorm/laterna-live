//! `MeEdit`: an ME as a new routing asks for it, and as it is saved with it.

use laterna_algo_frametime::FrameRate;
use laterna_show_types::ids::MeName;

/// An ME as it is to be saved: its name before (None: a new ME), its name, size, DSKs and frame rate (None: not
/// set, the show's). Its JSON is that of show.json's "mes", with "was".
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct MeEdit {
    pub was: Option<MeName>,
    pub name: MeName,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub dsks: Option<u32>,
    #[cfg_attr(feature = "ts", ts(as = "Option<f64>"))]
    pub frame_rate: Option<FrameRate>,
}
