//! `DisplayId`: a display an output window can be on.

/// A display, as the window system counts them (0: the first).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DisplayId(pub usize);
