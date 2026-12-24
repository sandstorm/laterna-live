//! `Clip`: a scene with a preset on a track, from here to there, and what it sets itself.

use std::collections::BTreeMap;

use laterna_source::{Param, ParamKind};
use serde::{Deserialize, Serialize};

use crate::show::ids::ControlName;
use crate::show::ids::{PresetSlot, SceneId};
use crate::show::color_wheel::Harmony;
use crate::show::state::{Animations, Preset, Values};
use super::keyframes::Keyframes;
use super::{is_length, is_moment};

/// A clip's number, its own within the timeline; it stays when the clip moves.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ClipId(pub u32);

/// A scene with one of the timeline's presets, from `start` for `length` seconds. It follows its preset when that changes; `values`
/// and `keyframes` are the clip's own and stay. Its JSON: `{"id": 1, "start": 6.5, "length": 8, "scene": "led/x",
/// "preset": 2, "fade": 1, "fadeOut": 2, "dissolve": 1, "values": {name: value}, "keyframes": {name: [{"at", "value", "ease"}]}}`, empty fields left
/// out.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename_all = "camelCase"))]
pub struct Clip {
    pub id: ClipId,
    /// seconds from the timeline's start
    pub start: f64,
    pub length: f64,
    pub scene: SceneId,
    /// None: the scene's defaults
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub preset: Option<PresetSlot>,
    /// seconds it takes to come in over what was there before (0: a cut)
    #[serde(default)]
    pub fade: f64,
    /// seconds before its end in which it goes out to nothing (0: a cut); `fade` and this fit into its length together
    #[serde(default)]
    pub fade_out: f64,
    /// seconds of a dissolve from the clip right before it, centred on its start (0: a cut): both are seen, mixed, from half of it
    /// before its start until half of it after. The clip before goes on past its end, this one is there before its start (the
    /// handles of a video editor). A clip with one has no `fade`, the clip before it no `fade_out`.
    #[serde(default, skip_serializing_if = "is_cut")]
    #[cfg_attr(feature = "ts", ts(as = "Option<f64>", optional))]
    pub dissolve: f64,
    /// values set in the clip, instead of the preset's
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Values>", optional))]
    pub values: Values,
    /// values that move, by name
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<ControlName, Keyframes>>", optional))]
    pub keyframes: BTreeMap<ControlName, Keyframes>,
}

/// Two fades that are longer than the clip by no more than this (seconds) fit into it: lengths are sums, and those are rounded.
const ROUNDING: f64 = 1e-6;

fn is_cut(dissolve: &f64) -> bool {
    *dissolve == 0.0
}

/// How a clip's scene is set at a moment.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ClipLook {
    /// every control's value but the events'
    pub values: Values,
    /// what the beat and the sound move, over the values
    pub animations: Animations,
    pub harmony: Option<Harmony>,
}

impl Clip {
    /// The moment it is over.
    pub fn end(&self) -> f64 {
        self.start + self.length
    }

    /// Whether it is on at `time`: from its start until just before its end.
    pub fn covers(&self, time: f64) -> bool {
        self.start <= time && time < self.end()
    }

    /// The moment it is seen first: its start, or half its dissolve before.
    pub fn seen_from(&self) -> f64 {
        self.start - self.dissolve / 2.0
    }

    /// How much of its start it takes to come in: its fade, or the half of its dissolve after its start.
    pub(super) fn coming_in(&self) -> f64 {
        self.fade + self.dissolve / 2.0
    }

    /// How far it has come in at `time`, 0..1 (1: it alone): by its dissolve, or by its fade.
    pub(super) fn come_in(&self, time: f64) -> f64 {
        let (from, length) = if self.dissolve > 0.0 { (self.seen_from(), self.dissolve) } else { (self.start, self.fade) };
        if length > 0.0 { ((time - from) / length).clamp(0.0, 1.0) } else { 1.0 }
    }

    /// How much of it is left at `time`, 1..0 while it goes out.
    pub(super) fn left(&self, time: f64) -> f64 {
        if self.fade_out > 0.0 { ((self.end() - time) / self.fade_out).clamp(0.0, 1.0) } else { 1.0 }
    }

    /// How the scene with the controls `params` is set at `time`: the defaults, over them the preset (`stored`: what is
    /// in the clip's slot), over that the clip's values, over that its keyframes. The beat and the sound move what the
    /// clip does not set itself. A value that does not fit its control is left out.
    pub(super) fn look(&self, params: &[Param], stored: Option<&Preset>, time: f64) -> ClipLook {
        let at = time - self.start;
        let value = |param: &Param| {
            let steps = matches!(param.kind, ParamKind::Choice { .. });
            let keyed = self.keyframes.get(param.name.as_str()).and_then(|keyframes| keyframes.value(at, steps));
            let own = || self.values.get(param.name.as_str()).cloned();
            let preset = || stored.and_then(|preset| preset.values.get(param.name.as_str()).cloned());
            let fits = |value: &laterna_source::ParamValue| value.fits(&param.kind);
            keyed.filter(fits).or_else(|| own().filter(fits)).or_else(|| preset().filter(fits)).unwrap_or_else(|| param.default.clone())
        };
        let values = params.iter().filter(|param| param.kind != ParamKind::Event).map(|param| (ControlName::of(param), value(param))).collect();
        let animations = stored.map(|preset| preset.animations.clone()).unwrap_or_default().into_iter().filter(|(name, _)| !self.sets(name)).collect();
        ClipLook { values, animations, harmony: stored.and_then(|preset| preset.harmony) }
    }

    /// As `look` at its start, before the scene's controls are known (its source loads): everything set, whether it fits
    /// or not.
    pub(super) fn first_look(&self, stored: Option<&Preset>) -> ClipLook {
        let mut values = stored.map(|preset| preset.values.clone()).unwrap_or_default();
        values.extend(self.values.clone());
        values.extend(self.keyframes.iter().filter_map(|(name, keyframes)| Some((name.clone(), keyframes.value(0.0, false)?))));
        ClipLook { values, ..self.look(&[], stored, self.start) }
    }

    /// Whether the clip sets `name` itself, instead of following its preset.
    pub fn sets(&self, name: &ControlName) -> bool {
        self.values.contains_key(name) || self.keyframes.get(name).is_some_and(|keyframes| !keyframes.is_empty())
    }

    /// Whether it can be a clip. An error: what is wrong with it.
    pub(super) fn check(&self) -> Result<(), String> {
        let wrong = |what: &str| Err(format!("clip {}: {}", self.id.0, what));
        if !is_moment(self.start) {
            return wrong("it starts before the timeline");
        }
        if !is_length(self.length) {
            return wrong("it has no length");
        }
        // (NaN is in no range)
        if !(0.0..=self.length).contains(&self.fade) {
            return wrong("its fade is longer than it, or none");
        }
        if !(0.0..=self.length - self.fade + ROUNDING).contains(&self.fade_out) {
            return wrong("its fade out is longer than the rest of it, or none");
        }
        if !(0.0..=2.0 * (self.length - self.fade_out + ROUNDING)).contains(&self.dissolve) {
            return wrong("its dissolve is longer than it, or none");
        }
        if self.dissolve > 0.0 && self.fade > 0.0 {
            return wrong("it has a dissolve and a fade");
        }
        match self.keyframes.iter().find(|(_, keyframes)| !keyframes.in_order()) {
            Some((name, _)) => wrong(&format!("the keyframes of {} are not in order", name)),
            None => Ok(()),
        }
    }

    /// Without the names that have no keyframes left.
    pub(super) fn without_empty_keyframes(mut self) -> Clip {
        self.keyframes.retain(|_, keyframes| !keyframes.is_empty());
        self
    }

    /// Only what makes sense (None: no clip at all).
    pub(super) fn cleaned(mut self) -> Option<Clip> {
        if !is_moment(self.start) || !is_length(self.length) {
            return None;
        }
        let within = |fade: f64, room: f64| if fade.is_finite() { fade.clamp(0.0, room) } else { 0.0 };
        self.fade = within(self.fade, self.length);
        self.fade_out = within(self.fade_out, self.length - self.fade);
        self.dissolve = within(self.dissolve, 2.0 * (self.length - self.fade_out));
        if self.dissolve > 0.0 {
            self.fade = 0.0;
        }
        self.keyframes = self.keyframes.into_iter().map(|(name, keyframes)| (name, keyframes.cleaned())).collect();
        Some(self.without_empty_keyframes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_source::ParamValue;
    use serde_json::json;

    fn param(name: &str, kind: ParamKind, default: ParamValue) -> Param {
        Param { name: name.into(), label: name.into(), kind, default }
    }

    fn clip(json: serde_json::Value) -> Clip {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn follows_its_preset_but_for_its_own() {
        let float = || ParamKind::Float { min: None, max: None };
        let params = [
            param("speed", float(), ParamValue::Float(1.0)),
            param("size", float(), ParamValue::Float(1.0)),
            param("width", float(), ParamValue::Float(1.0)),
            param("tilt", float(), ParamValue::Float(1.0)),
            param("flash", ParamKind::Event, ParamValue::Bool(false)),
        ];
        let beat = json!({"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1});
        let preset = |size: f64| serde_json::from_value::<Preset>(json!({"values": {"size": size, "width": size, "tilt": size}, "animations": {"size": beat, "tilt": beat}})).unwrap();
        let c = clip(json!({"id": 1, "start": 10, "length": 8, "scene": "g/a", "preset": 2, "values": {"width": 7},
            "keyframes": {"tilt": [{"at": 0, "value": 0, "ease": "line"}, {"at": 4, "value": 1, "ease": "line"}]}}));
        let at = |size: f64, time: f64| c.look(&params, Some(&preset(size)), time);
        let values = |look: &ClipLook| look.values.values().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
        assert_eq!(values(&at(3.0, 12.0)), [3.0, 1.0, 0.5, 7.0], "size, speed, tilt, width; no event");
        assert_eq!(values(&at(4.0, 14.0)), [4.0, 1.0, 1.0, 7.0], "the preset stored anew");
        assert_eq!(at(3.0, 12.0).animations.keys().collect::<Vec<_>>(), ["size"], "the beat does not move what has keyframes");
        assert_eq!(values(&c.look(&params, None, 10.0)), [1.0, 1.0, 0.0, 7.0], "an empty slot: the defaults");
    }

    #[test]
    fn what_does_not_fit_is_left_out() {
        let params = [param("tint", ParamKind::Color, ParamValue::Color([1.0; 4])), param("mode", ParamKind::Choice { values: vec![0.0, 1.0], labels: vec![] }, ParamValue::Float(0.0))];
        let c = clip(json!({"id": 1, "start": 0, "length": 8, "scene": "g/a", "values": {"tint": 3},
            "keyframes": {"mode": [{"at": 0, "value": 0}, {"at": 4, "value": 1}]}}));
        let look = c.look(&params, None, 3.9);
        assert_eq!((&look.values["tint"], &look.values["mode"]), (&ParamValue::Color([1.0; 4]), &ParamValue::Float(0.0)), "a choice jumps");
    }
}
