//! A scene's values set: one, a colour by its hue, all at once; reset, presets, randomize.

use std::collections::BTreeMap;

use laterna_show_types::ids::{ControlName, PresetSlot, SceneId};
use laterna_show_types::colour::hue;
use laterna_core::show::palette::Palette;
use laterna_show_types::controls::{Animations, PRESETS, Values};
use laterna_source::{Param, ParamKind, ParamValue};

use super::controls::Controls;

impl Controls {
    /// Sets a control of `scene` (live wherever it runs). An event fires once and is not kept. A value that
    /// does not fit its control is refused (logged).
    pub(super) fn set_param(&self, scene: &SceneId, name: &ControlName, value: ParamValue) {
        let kind = self.param_defs(scene).into_iter().find(|p| *name == *p.name).map(|p| p.kind);
        if let Some(kind) = kind.as_ref().filter(|kind| !value.fits(kind)) {
            return log::warn!("{} {}: {} is no value for a control of kind {:?}", scene, name, value.to_json(), kind);
        }
        // a colour connected to the main one: that turns too
        if let Some((main, turned)) = self.main_turned_by(scene, name, &value) {
            self.set_param(scene, &main, turned);
        }
        if kind != Some(ParamKind::Event) {
            self.state.change(|state| state.clone().with_controls(scene, |controls| controls.with_value(name, value.clone())));
        }
        for source in self.sources.running(scene) {
            source.set_param(name, self.for_source(value.clone()));
        }
    }

    /// Where the fader of each colour of `scene` is (laterna-show-types' `colour::hue`), as it is now, in the `palette` its ME keeps:
    /// {name: 0..1}.
    pub fn hues(&self, scene: &SceneId, palette: Option<&Palette>) -> BTreeMap<ControlName, f64> {
        let defs = self.own_params(scene);
        if !defs.iter().any(|p| p.kind == ParamKind::Color) {
            return BTreeMap::new();
        }
        let (values, animations) = (self.state.values(scene), self.animation_values(scene, palette));
        let set = self.hues.lock();
        let pos = |param: &Param| {
            let now = animations.get(param.name.as_str()).or(values.get(param.name.as_str())).unwrap_or(&param.default).as_color()?;
            let key = (scene.clone(), ControlName::of(param));
            let pos = hue::pos(now, set.get(&key));
            Some((key.1, pos))
        };
        defs.iter().filter(|p| p.kind == ParamKind::Color).filter_map(pos).collect()
    }

    /// Moves the fader of the colour `name` to `pos` (0..1).
    pub(super) fn set_hue(&self, scene: &SceneId, name: &ControlName, pos: f64) {
        let Some(param) = self.own_params(scene).into_iter().find(|p| *name == *p.name && p.kind == ParamKind::Color) else { return };
        let Some(now) = self.state.values(scene).get(name).unwrap_or(&param.default).as_color() else { return };
        self.set_param(scene, name, self.hue_moved(scene, name, now, pos));
    }

    /// The colour `now` with the fader of `name` moved to `pos` (remembered: `hue::Set`).
    pub(super) fn hue_moved(&self, scene: &SceneId, name: &ControlName, now: [f64; 4], pos: f64) -> ParamValue {
        let key = (scene.clone(), name.clone());
        let mut hues = self.hues.lock();
        let set = hue::moved(now, hues.get(&key), pos);
        hues.insert(key, set);
        set.value()
    }

    /// Sets all controls of `scene` to `values`, the ones missing there to their defaults.
    pub(super) fn set_all(&self, scene: &SceneId, values: Values) {
        let defs = self.param_defs(scene);
        let running = self.sources.running(scene);
        for param in defs.iter().filter(|p| p.kind != ParamKind::Event) {
            let value = values.get(param.name.as_str()).cloned().unwrap_or_else(|| param.default.clone());
            for source in &running {
                source.set_param(&ControlName::of(param), self.for_source(value.clone()));
            }
        }
        self.state.change(|state| state.clone().with_controls(scene, |controls| controls.with_values(values)));
    }

    /// Back to the defaults, nothing animated, each colour on its own.
    pub(super) fn reset(&self, scene: &SceneId) {
        self.set_harmony(scene, None);
        self.set_animations(scene, Animations::new());
        self.set_all(scene, Values::new());
    }

    /// Stores the current values, and what they follow, in slot `slot` (1..=14).
    pub(super) fn store_preset(&self, scene: &SceneId, slot: PresetSlot) {
        if !(1..=PRESETS).contains(&slot.number()) {
            return;
        }
        let values = self.state.values(scene);
        let value_of = |param: &Param| values.get(param.name.as_str()).cloned().unwrap_or_else(|| param.default.clone());
        let stored: Values = self.param_defs(scene).iter().filter(|p| p.kind != ParamKind::Event).map(|p| (ControlName::of(p), value_of(p))).collect();
        self.state.change(|state| state.clone().with_controls(scene, |controls| controls.with_preset(slot, stored)));
    }

    /// Recalls slot `slot` (an empty slot does nothing).
    pub(super) fn recall_preset(&self, scene: &SceneId, slot: PresetSlot) {
        if let Some(preset) = self.state.read(|state| state.controls(scene).preset(slot).cloned()) {
            self.set_harmony(scene, preset.harmony);
            self.set_animations(scene, preset.animations);
            self.set_all(scene, preset.values);
        }
    }

    /// Randomizing leaves `name` as it is (`pinned`), or not.
    pub(super) fn pin(&self, scene: &SceneId, name: &ControlName, pinned: bool) {
        self.state.change(|state| state.clone().with_controls(scene, |controls| controls.with_pinned(name, pinned)));
    }

    /// New values for the floats (with a range), colours (alpha kept) and points (with a range); not for those pinned.
    pub(super) fn randomize(&self, scene: &SceneId) {
        let mut values = self.state.values(scene);
        let pinned = self.state.read(|state| state.controls(scene).clone());
        let rnd = || {
            // xorshift64
            let mut state = self.rng.lock();
            *state ^= *state << 13;
            *state ^= *state >> 7;
            *state ^= *state << 17;
            (*state >> 11) as f64 / (1u64 << 53) as f64
        };
        for param in self.own_params(scene).into_iter().filter(|param| !pinned.is_pinned(&ControlName::of(param))) {
            let value = match &param.kind {
                ParamKind::Float { min: Some(a), max: Some(b) } => ParamValue::Float(a + (b - a) * rnd()),
                ParamKind::Color => {
                    let alpha = values.get(param.name.as_str()).unwrap_or(&param.default).as_color().map_or(1.0, |c| c[3]);
                    ParamValue::Color([rnd(), rnd(), rnd(), alpha])
                }
                ParamKind::Point { min: Some(a), max: Some(b) } => ParamValue::Point([a[0] + (b[0] - a[0]) * rnd(), a[1] + (b[1] - a[1]) * rnd()]),
                _ => continue,
            };
            values.insert(ControlName::of(&param), value);
        }
        self.set_all(scene, values);
    }
}
