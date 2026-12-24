//! `SceneControls`: one scene's control values (`ParamValue`), what moves them (`Animation`: the beat, the sound),
//! what moved each last, its presets (`Preset`), and which values the dice leave alone (pinned).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use laterna_source::ParamValue;

use crate::show::ids::ControlName;
use crate::show::ids::PresetSlot;
use crate::show::color_wheel::Harmony;
use super::animation::Animation;
use super::values::{Animations, Values, PRESETS};

/// One scene's controls as set. Its JSON: `{"values": {name: value}, "harmony": "triad", "animations": {name: animation},
/// "lastAnimations": {name: {mode: animation}}, "presets": {"1".."14": {"values": {…}, "animations": {…}}}}`, empty
/// fields left out. A scene with nothing set is not stored.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct SceneControls {
    /// the values set (the others are at their defaults)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Values>", optional))]
    pub(super) values: Values,
    /// how its colours are connected (None: each on its own)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub(super) harmony: Option<Harmony>,
    /// what moves a value (the others are fixed)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Animations>", optional))]
    pub(super) animations: Animations,
    /// what moved a value last, by mode ("beat", "audio"): what cycling the value's button brings back
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<ControlName, BTreeMap<String, Animation>>>", optional))]
    pub(super) last_animations: BTreeMap<ControlName, BTreeMap<String, Animation>>,
    /// the slots that hold something
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<PresetSlot, Preset>>", optional))]
    pub(super) presets: BTreeMap<PresetSlot, Preset>,
    /// the values that randomizing leaves as they are (a background colour that must stay)
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ControlName>>", optional))]
    pub(super) pinned: BTreeSet<ControlName>,
}

/// A preset: every value, and what moved them, when it was stored.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Preset {
    pub values: Values,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub harmony: Option<Harmony>,
    /// empty: nothing moved
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Animations>", optional))]
    pub animations: Animations,
}

impl SceneControls {
    /// The values set (the rest are at their defaults).
    pub fn values(&self) -> &Values {
        &self.values
    }

    pub fn with_value(mut self, name: &ControlName, v: ParamValue) -> SceneControls {
        self.values.insert(name.clone(), v);
        self
    }

    /// With all values (none: all at their defaults).
    pub fn with_values(self, values: Values) -> SceneControls {
        SceneControls { values, ..self }
    }

    /// How its colours are connected (None: each on its own).
    pub fn harmony(&self) -> Option<Harmony> {
        self.harmony
    }

    pub fn with_harmony(self, harmony: Option<Harmony>) -> SceneControls {
        SceneControls { harmony, ..self }
    }

    /// What moves the values (the others are fixed).
    pub fn animations(&self) -> &Animations {
        &self.animations
    }

    pub fn with_animations(self, animations: Animations) -> SceneControls {
        SceneControls { animations, ..self }
    }

    /// What moved `name` last, by mode ("beat", "audio").
    pub fn last_animations(&self, name: &ControlName) -> BTreeMap<String, Animation> {
        self.last_animations.get(name).cloned().unwrap_or_default()
    }

    /// With `old` kept as what moved `name` last in its mode.
    pub fn with_last_animation(mut self, name: &ControlName, old: Animation) -> SceneControls {
        self.last_animations.entry(name.clone()).or_default().insert(old.mode().to_string(), old);
        self
    }

    /// Whether randomizing leaves `name` as it is.
    pub fn is_pinned(&self, name: &ControlName) -> bool {
        self.pinned.contains(name)
    }

    /// `name` pinned (randomizing leaves it as it is), or not.
    pub fn with_pinned(mut self, name: &ControlName, pinned: bool) -> SceneControls {
        if pinned {
            self.pinned.insert(name.clone());
        } else {
            self.pinned.remove(name);
        }
        self
    }

    /// Which slots (1..=14 at 0..14) hold something.
    pub fn filled_slots(&self) -> [bool; PRESETS] {
        std::array::from_fn(|k| self.presets.contains_key(&PresetSlot(k as u8 + 1)))
    }

    /// The preset in `slot` (None: empty).
    pub fn preset(&self, slot: PresetSlot) -> Option<&Preset> {
        self.presets.get(&slot)
    }

    /// With `values`, what moves them and how the colours are connected now, in `slot` (another than 1..=14: unchanged).
    pub fn with_preset(mut self, slot: PresetSlot, values: Values) -> SceneControls {
        if (1..=PRESETS).contains(&slot.number()) {
            self.presets.insert(slot, Preset { values, harmony: self.harmony, animations: self.animations.clone() });
        }
        self
    }

    /// Only what makes sense: slots 1..=14.
    pub(super) fn cleaned(mut self) -> SceneControls {
        self.presets.retain(|slot, _| (1..=PRESETS).contains(&slot.number()));
        self
    }

    /// Nothing set: not worth storing.
    pub(super) fn is_empty(&self) -> bool {
        *self == SceneControls::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn animation(v: serde_json::Value) -> Animation {
        serde_json::from_value::<Animation>(v).unwrap()
    }

    #[test]
    fn presets_and_animations() {
        let up = animation(json!({"mode": "audio", "band": "all", "from": 0, "to": 1}));
        let c = SceneControls::default().with_animations(Animations::from([("level".into(), up)]));
        let c = c.with_preset(PresetSlot(4), Values::from([("level".into(), ParamValue::Float(0.5))])).with_preset(PresetSlot(15), Values::new());
        assert_eq!(c.filled_slots(), std::array::from_fn(|k| k == 3));
        assert_eq!(c.preset(PresetSlot(4)).unwrap().animations["level"], up);
        let c = c.with_last_animation(&"level".into(), up).with_last_animation(&"level".into(), animation(json!({"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1})));
        assert_eq!(c.last_animations(&"level".into()).keys().collect::<Vec<_>>(), ["audio", "beat"]);
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(v["presets"]["4"]["values"], json!({"level": 0.5}));
        assert_eq!(serde_json::from_value::<SceneControls>(v).unwrap(), c, "read as written");
    }
}
