//! A scene's controls as they are set: their `Values`, what moves them (`Animation`: the beat, the sound), and both kept
//! in a slot (`Preset`).

mod animation;
mod preset;
mod values;

pub use animation::{Animation, AnimationJson, Band, Curve, Each, EachJson, End, Ends, Signal, PICKED_CURVES};
pub use preset::Preset;
pub use values::{for_source, Animations, Values, PRESETS, SHOW_FILE};
