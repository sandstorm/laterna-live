//! The scenes' control values (`ParamValue`), their presets and what moves the values (`Animation`: the beat, the
//! sound). Whether a value fits its control is checked where the controls are known (`ParamValue::fits`).

use std::collections::BTreeMap;

use laterna_source::ParamValue;

use super::animation::Animation;
use super::ShowState;

/// Control values by name.
pub type Values = BTreeMap<String, ParamValue>;

/// What moves values, by name.
pub type Animations = BTreeMap<String, Animation>;

/// Preset slots per scene.
pub const PRESETS: usize = 14;

/// A value naming a file in the show's folder starts with this: "show:images/x.png" (an image the page uploaded).
pub const SHOW_FILE: &str = "show:";

/// A value as the source takes it: a file of the show's folder ("show:images/x.png") as its full path.
pub fn for_source(root: &std::path::Path, v: ParamValue) -> ParamValue {
    match v.as_str().and_then(|s| s.strip_prefix(SHOW_FILE)) {
        Some(rest) => ParamValue::Text(root.join(rest).to_string_lossy().into_owned()),
        None => v,
    }
}

impl ShowState {
    /// The values set for the scene `id` (the rest are at their defaults).
    pub fn values(&self, id: &str) -> Values {
        self.values.get(id).cloned().unwrap_or_default()
    }

    pub fn with_value(mut self, id: &str, name: &str, v: ParamValue) -> ShowState {
        self.values.entry(id.to_string()).or_default().insert(name.to_string(), v);
        self
    }

    /// With all values of `id` (none: all at their defaults).
    pub fn with_values(mut self, id: &str, values: Values) -> ShowState {
        if values.is_empty() {
            self.values.remove(id);
        } else {
            self.values.insert(id.to_string(), values);
        }
        self
    }

    /// Which preset slots of `id` hold something.
    pub fn presets(&self, id: &str) -> [bool; PRESETS] {
        let p = self.presets.get(id);
        std::array::from_fn(|k| p.is_some_and(|p| p.contains_key(&(k + 1).to_string())))
    }

    /// With `values`, and what moves the values of `id` now, in slot `k` (1..=14; another slot: unchanged).
    pub fn with_preset(mut self, id: &str, k: usize, values: Values) -> ShowState {
        if !(1..=PRESETS).contains(&k) {
            return self;
        }
        self.presets.entry(id.to_string()).or_default().insert(k.to_string(), values);
        let animations = self.animations.get(id).cloned();
        self.preset_animations.entry(id.to_string()).or_default().insert(k.to_string(), animations);
        self
    }

    /// Slot `k` of `id`: the values and what moved them (None: empty).
    pub fn preset(&self, id: &str, k: usize) -> Option<(Values, Animations)> {
        let values = self.presets.get(id)?.get(&k.to_string())?.clone();
        let animations = self.preset_animations.get(id).and_then(|p| p.get(&k.to_string())).cloned().flatten().unwrap_or_default();
        Some((values, animations))
    }

    /// What moves the values of `id` (the others are fixed).
    pub fn animations(&self, id: &str) -> Animations {
        self.animations.get(id).cloned().unwrap_or_default()
    }

    pub fn with_animations(mut self, id: &str, animations: Animations) -> ShowState {
        if animations.is_empty() {
            self.animations.remove(id);
        } else {
            self.animations.insert(id.to_string(), animations);
        }
        self
    }

    /// What moved `name` of `id` last, by mode ("beat", "audio").
    pub fn kept_animations(&self, id: &str, name: &str) -> Animations {
        self.last_animations.get(id).and_then(|m| m.get(name)).cloned().unwrap_or_default()
    }

    /// With `old` kept as what moved `name` of `id` last in its mode.
    pub fn with_kept_animation(mut self, id: &str, name: &str, old: Animation) -> ShowState {
        self.last_animations.entry(id.to_string()).or_default().entry(name.to_string()).or_default().insert(old.mode().to_string(), old);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::brightness::Brightness;
    use crate::show::state::OnAir;
    use serde_json::json;

    fn animation(v: serde_json::Value) -> Animation {
        serde_json::from_value::<Animation>(v).unwrap()
    }

    #[test]
    fn presets_and_animations() {
        let up = animation(json!({"mode": "audio", "band": "all", "from": 0, "to": 1}));
        let s = ShowState::default().with_animations("x", Animations::from([("level".to_string(), up)]));
        let s = s.with_preset("x", 4, Values::from([("level".to_string(), ParamValue::Float(0.5))])).with_preset("x", 15, Values::new());
        assert_eq!(s.presets("x"), std::array::from_fn(|k| k == 3));
        assert_eq!(s.preset("x", 4).unwrap().1["level"], up);
        let s = s.with_kept_animation("x", "level", up).with_kept_animation("x", "level", animation(json!({"mode": "beat", "curve": "sine", "beats": 4, "from": 0, "to": 1})));
        assert_eq!(s.kept_animations("x", "level").keys().collect::<Vec<_>>(), ["audio", "beat"]);
    }

    #[test]
    fn a_change_is_a_new_value() {
        let before = ShowState::default().with_value("x", "level", ParamValue::Float(1.0)).with_selected(Some("x".into()));
        let after = before.clone().with_value("x", "level", ParamValue::Float(2.0)).with_selected(None).with_brightness("LED", Brightness::new(7.0));
        assert_eq!((before.values("x")["level"].clone(), before.selected(), before.brightness("LED")), (ParamValue::Float(1.0), Some("x"), Brightness::FULL), "the old one is as it was");
        assert_eq!((after.values("x")["level"].clone(), after.selected(), after.brightness("LED")), (ParamValue::Float(2.0), None, Brightness::FULL));
        assert_eq!(after.clone().with_values("x", Values::new()).values("x"), Values::new(), "no values: the defaults");
        assert_eq!(after.with_on_air("A", OnAir { program: None, preview: Some("x".into()) }).without_on_air().on_air("A"), None);
    }

    #[test]
    fn a_show_file_for_the_source() {
        let root = std::path::Path::new("/show");
        assert_eq!(for_source(root, ParamValue::Text("show:images/a.png".into())), ParamValue::Text("/show/images/a.png".into()));
        assert_eq!(for_source(root, ParamValue::Text("a.png".into())), ParamValue::Text("a.png".into()));
    }
}
