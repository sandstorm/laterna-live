//! The scenes' control values, their presets and what the values follow (the beat, the sound). Values and follows
//! stay JSON: a value's type is its control's (`laterna_source::Param`), and a follow is checked where it is used.

use serde_json::{Map, Value};

use super::ShowState;

/// Control values by name.
pub type Values = Map<String, Value>;

/// Preset slots per scene.
pub const PRESETS: usize = 14;

/// A value naming a file in the show's folder starts with this: "show:images/x.png" (an image the page uploaded).
pub const SHOW_FILE: &str = "show:";

/// A value as the source takes it: a file of the show's folder ("show:images/x.png") as its full path.
pub fn for_source(root: &std::path::Path, v: Value) -> Value {
    match v.as_str().and_then(|s| s.strip_prefix(SHOW_FILE)) {
        Some(rest) => Value::String(root.join(rest).to_string_lossy().into_owned()),
        None => v,
    }
}

impl ShowState {
    /// The values set for the scene `id` (the rest are at their defaults).
    pub fn values(&self, id: &str) -> Values {
        self.params.get(id).cloned().unwrap_or_default()
    }

    pub fn with_value(mut self, id: &str, name: &str, v: Value) -> ShowState {
        self.params.entry(id.to_string()).or_default().insert(name.to_string(), v);
        self
    }

    /// With all values of `id` (none: all at their defaults).
    pub fn with_values(mut self, id: &str, values: Values) -> ShowState {
        if values.is_empty() {
            self.params.remove(id);
        } else {
            self.params.insert(id.to_string(), values);
        }
        self
    }

    /// Which preset slots of `id` hold something.
    pub fn presets(&self, id: &str) -> [bool; PRESETS] {
        let p = self.presets.get(id);
        std::array::from_fn(|k| p.is_some_and(|p| p.contains_key(&(k + 1).to_string())))
    }

    /// With `values`, and what the values of `id` follow now, in slot `k` (1..=14; another slot: unchanged).
    pub fn with_preset(mut self, id: &str, k: usize, values: Values) -> ShowState {
        if !(1..=PRESETS).contains(&k) {
            return self;
        }
        self.presets.entry(id.to_string()).or_default().insert(k.to_string(), values);
        let follows = self.follows.get(id).cloned();
        self.preset_follows.entry(id.to_string()).or_default().insert(k.to_string(), follows);
        self
    }

    /// Slot `k` of `id`: the values and what they followed (None: empty).
    pub fn preset(&self, id: &str, k: usize) -> Option<(Values, Values)> {
        let values = self.presets.get(id)?.get(&k.to_string())?.clone();
        let follows = self.preset_follows.get(id).and_then(|p| p.get(&k.to_string())).cloned().flatten().unwrap_or_default();
        Some((values, follows))
    }

    /// What the values of `id` follow: {name: follow} (the others are fixed).
    pub fn follows(&self, id: &str) -> Values {
        self.follows.get(id).cloned().unwrap_or_default()
    }

    pub fn with_follows(mut self, id: &str, follows: Values) -> ShowState {
        if follows.is_empty() {
            self.follows.remove(id);
        } else {
            self.follows.insert(id.to_string(), follows);
        }
        self
    }

    /// What `name` of `id` followed last, per mode ({"beat": …, "audio": …}).
    pub fn kept_follows(&self, id: &str, name: &str) -> Values {
        self.follows_off.get(id).and_then(|m| m.get(name)).and_then(|kept| kept.as_object()).cloned().unwrap_or_default()
    }

    /// With `old` (a follow) kept as what `name` of `id` followed last in its mode.
    pub fn with_kept_follow(mut self, id: &str, name: &str, old: Value) -> ShowState {
        let mut kept = self.kept_follows(id, name);
        kept.insert(old["mode"].as_str().unwrap_or_default().to_string(), old);
        self.follows_off.entry(id.to_string()).or_default().insert(name.to_string(), Value::Object(kept));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn presets_and_follows() {
        let up = json!({"mode": "audio", "band": "all"});
        let s = ShowState::default().with_follows("x", Values::from_iter([("level".to_string(), up.clone())]));
        let s = s.with_preset("x", 4, Values::from_iter([("level".to_string(), json!(0.5))])).with_preset("x", 15, Values::new());
        assert_eq!(s.presets("x"), std::array::from_fn(|k| k == 3));
        assert_eq!(s.preset("x", 4).unwrap().1["level"], up);
        let s = s.with_kept_follow("x", "level", up.clone()).with_kept_follow("x", "level", json!({"mode": "beat", "curve": "sine"}));
        assert_eq!(s.kept_follows("x", "level").keys().collect::<Vec<_>>(), ["audio", "beat"]);
    }

    #[test]
    fn a_change_is_a_new_value() {
        let before = ShowState::default().with_value("x", "level", json!(1)).with_sel(Some("x".into()));
        let after = before.clone().with_value("x", "level", json!(2)).with_sel(None).with_brightness("LED", 7.0);
        assert_eq!((before.values("x")["level"].clone(), before.sel(), before.brightness("LED")), (json!(1), Some("x"), 1.0), "the old one is as it was");
        assert_eq!((after.values("x")["level"].clone(), after.sel(), after.brightness("LED")), (json!(2), None, 1.0));
        assert_eq!(after.clone().with_values("x", Values::new()).values("x"), Values::new(), "no values: the defaults");
        assert_eq!(after.with_last_on("A", (None, Some("x".into()))).without_on_air().last_on("A"), None);
    }
}
