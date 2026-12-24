//! The controls of a scene.

use laterna_source::ParamValue;
use serde::{Deserialize, Serialize};

use crate::show::ids::ControlName;
use crate::show::color_wheel::Harmony;
use crate::show::ids::PresetSlot;
use crate::show::state::Animation;

/// The controls of a scene (a SEL strip, faders).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SceneCommand {
    /// a control's value (kept; an event fires once)
    SetValue { name: ControlName, value: ParamValue },
    /// a colour's fader: its hue, 0..1
    Hue { name: ControlName, pos: f64 },
    /// what moves the value from now on: the beat or the sound (None: fixed again)
    SetAnimation { name: ControlName, animation: Option<Animation> },
    /// the button over a fader: fixed, the beat, the sound, fixed again
    CycleAnimation { name: ControlName },
    /// how the scene's colours are connected from now on (None: each on its own)
    SetHarmony { harmony: Option<Harmony> },
    StorePreset { slot: PresetSlot },
    RecallPreset { slot: PresetSlot },
    /// every value back to its default
    Reset,
    /// new floats, colours and points within their ranges (but those pinned)
    Randomize,
    /// randomizing leaves the value as it is (true), or not
    Pin { name: ControlName, pinned: bool },
}
