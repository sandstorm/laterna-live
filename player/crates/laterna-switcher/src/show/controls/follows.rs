//! What a scene's values follow (the beat, the sound), kept, cycled, and handed to its running sources.

use std::sync::Arc;

use laterna_core::api::command::BeatCommand;
use laterna_core::show::state::Values;
use laterna_source::ParamKind;
use serde_json::{json, Value};

use super::controls::Controls;
use crate::show::beat::{Ends, Follow};
use crate::source::AUDIO;

impl Controls {
    /// What the values of a source follow; only of controls that are numbers or colours, with ends of their kind.
    pub(super) fn follows_of(&self, id: &str) -> crate::source::Follows {
        let defs = self.param_defs(id);
        let fits = |n: &str, a: &Follow| defs.iter().find(|p| p.name == n).is_none_or(|p| matches!((&p.kind, a.ends), (ParamKind::Float { .. }, Ends::Numbers(..)) | (ParamKind::Color, Ends::Colors(..))));
        Arc::new(self.state.follows(id).iter().filter_map(|(n, v)| Some((n.clone(), Follow::parse(v)?))).filter(|(n, a)| fits(n, a)).collect())
    }

    /// The values of `id` that follow something, as they are now.
    pub fn follow_values(&self, id: &str) -> Values {
        let now = self.beat.now(self.beat.time());
        let level = self.state.values(id).get(AUDIO).and_then(|v| v.as_f64()).unwrap_or(1.0);
        self.follows_of(id).iter().map(|(n, a)| (n.clone(), a.value(n, &now, level))).collect()
    }

    pub(super) fn set_follows(&self, id: &str, follows: Values) {
        self.state.change(|s| s.clone().with_follows(id, follows));
        let a = self.follows_of(id);
        for s in self.sources.running(id) {
            s.set_follows(&self.beat, a.clone());
        }
    }

    /// The value `name` follows this from now on (null: fixed again, at what it was set to).
    pub fn set_follow(&self, id: &str, name: &str, v: &Value) -> Result<(), String> {
        let mut all = self.state.follows(id);
        if !v.is_null() {
            Follow::parse(v).ok_or("anim {mode: beat | audio, curve, beats | band, each, soft, from, to}")?;
        }
        // what it followed is kept, one per mode, for `next_anim`
        if let Some(old) = all.remove(name).filter(|old| old["mode"] != v["mode"]) {
            self.state.change(|s| s.clone().with_kept_follow(id, name, old));
        }
        if !v.is_null() {
            all.insert(name.to_string(), v.clone());
        }
        self.set_follows(id, all);
        if v.is_null() {
            let fixed = self.state.values(id).get(name).cloned().or_else(|| self.param_defs(id).iter().find(|p| p.name == name).map(|p| p.default.clone()));
            if let Some(v) = fixed {
                for s in self.sources.running(id) {
                    s.set_param(name, self.for_source(v.clone()));
                }
            }
        }
        Ok(())
    }

    /// The button over a fader: fixed, then with the beat, then with the sound, then fixed again. Beat and sound as they
    /// were last for this value, else: a number goes up and down over 4 beats, or with the level of the bass, between its
    /// value and the farther end of its range; a colour is another one on each beat, or at each hit of the bass.
    pub fn next_anim(&self, id: &str, name: &str) {
        let now = self.state.follows(id).get(name).cloned();
        let mode = match now.as_ref().and_then(|a| a["mode"].as_str()) {
            None => "beat",
            Some("beat") => "audio",
            Some(_) => return self.follow(id, name, &Value::Null),
        };
        if let Some(last) = self.state.read(|s| s.kept_follows(id, name)).get(mode).filter(|a| Follow::parse(a).is_some()) {
            return self.follow(id, name, last);
        }
        let Some(p) = self.own_params(id).into_iter().find(|p| p.name == name) else { return };
        let value = self.state.values(id).get(name).cloned().unwrap_or_else(|| p.default.clone());
        let color = p.kind == ParamKind::Color;
        let (from, to) = match (now, &p.kind) {
            // the ends it has
            (Some(a), _) => (a["from"].clone(), a["to"].clone()),
            (None, ParamKind::Color) => {
                let Some(c) = laterna_core::show::hue::color_of(&value) else { return };
                (json!(c), json!([1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]]))
            }
            (None, ParamKind::Float { min: Some(min), max: Some(max) }) => {
                let v = value.as_f64().unwrap_or(*min);
                (json!(v), json!(if max - v >= v - min { max } else { min }))
            }
            _ => return,
        };
        let a = match (mode, color) {
            ("beat", false) => json!({"mode": "beat", "curve": "sine", "beats": 4, "from": from, "to": to}),
            ("beat", true) => json!({"mode": "beat", "curve": "randomColor", "beats": 1, "from": from, "to": to}),
            (_, false) => json!({"mode": "audio", "band": "bass", "each": "level", "from": from, "to": to}),
            (_, true) => json!({"mode": "audio", "band": "bass", "each": "randomColor", "from": from, "to": to}),
        };
        self.follow(id, name, &a);
    }

    pub(super) fn follow(&self, id: &str, name: &str, to: &Value) {
        if let Err(e) = self.set_follow(id, name, to) {
            log::warn!("{} {}: {}", id, name, e);
        }
    }

    /// A command to the beat; its settings are kept.
    pub fn beat(&self, c: BeatCommand) {
        if let Some(b) = self.beat.command(c) {
            self.state.change(|s| s.clone().with_beat(b));
        }
    }
}
