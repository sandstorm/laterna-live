//! A scene's values set: one, a colour by its hue, all at once; reset, presets, randomize.

use std::collections::BTreeMap;

use laterna_core::api::command::PresetSlot;
use laterna_core::show::hue;
use laterna_core::show::palette::Palette;
use laterna_core::show::state::{Animations, PRESETS, Values};
use laterna_source::{Param, ParamKind, ParamValue};

use super::controls::Controls;

impl Controls {
    /// Sets a control of the scene `id` (live wherever it runs). An event fires once and is not kept. A value that
    /// does not fit its control is refused (logged).
    pub fn set_param(&self, id: &str, name: &str, value: ParamValue) {
        let kind = self.param_defs(id).into_iter().find(|p| p.name == name).map(|p| p.kind);
        if let Some(kind) = kind.as_ref().filter(|kind| !value.fits(kind)) {
            return log::warn!("{} {}: {} is no value for a control of kind {:?}", id, name, value.to_json(), kind);
        }
        // a colour connected to the main one: that turns too
        if let Some((main, turned)) = self.main_turned_by(id, name, &value) {
            self.set_param(id, &main, turned);
        }
        if kind != Some(ParamKind::Event) {
            self.state.change(|state| state.clone().with_controls(id, |controls| controls.with_value(name, value.clone())));
        }
        for source in self.sources.running(id) {
            source.set_param(name, self.for_source(value.clone()));
        }
    }

    /// Where the fader of each colour of `id` is (laterna-core's `hue`), as it is now, in the `palette` its ME keeps:
    /// {name: 0..1}.
    pub fn hues(&self, id: &str, palette: Option<&Palette>) -> BTreeMap<String, f64> {
        let defs = self.own_params(id);
        if !defs.iter().any(|p| p.kind == ParamKind::Color) {
            return BTreeMap::new();
        }
        let (values, animations) = (self.state.values(id), self.animation_values(id, palette));
        let set = self.hues.lock();
        let pos = |param: &Param| {
            let now = animations.get(&param.name).or(values.get(&param.name)).unwrap_or(&param.default).as_color()?;
            Some((param.name.clone(), hue::pos(now, set.get(&(id.to_string(), param.name.clone())))))
        };
        defs.iter().filter(|p| p.kind == ParamKind::Color).filter_map(pos).collect()
    }

    /// Moves the fader of the colour `name` to `pos` (0..1).
    pub fn set_hue(&self, id: &str, name: &str, pos: f64) {
        let Some(param) = self.own_params(id).into_iter().find(|p| p.name == name && p.kind == ParamKind::Color) else { return };
        let Some(now) = self.state.values(id).get(name).unwrap_or(&param.default).as_color() else { return };
        self.set_param(id, name, self.hue_moved(id, name, now, pos));
    }

    /// The colour `now` with the fader of `name` moved to `pos` (remembered: `hue::Set`).
    pub(super) fn hue_moved(&self, id: &str, name: &str, now: [f64; 4], pos: f64) -> ParamValue {
        let key = (id.to_string(), name.to_string());
        let mut hues = self.hues.lock();
        let set = hue::moved(now, hues.get(&key), pos);
        hues.insert(key, set);
        set.value()
    }

    /// Sets all controls of `id` to `values`, the ones missing there to their defaults.
    pub(super) fn set_all(&self, id: &str, values: Values) {
        let defs = self.param_defs(id);
        let running = self.sources.running(id);
        for param in defs.iter().filter(|p| p.kind != ParamKind::Event) {
            let value = values.get(&param.name).cloned().unwrap_or_else(|| param.default.clone());
            for source in &running {
                source.set_param(&param.name, self.for_source(value.clone()));
            }
        }
        self.state.change(|state| state.clone().with_controls(id, |controls| controls.with_values(values)));
    }

    /// Back to the defaults, nothing animated, each colour on its own.
    pub fn reset(&self, id: &str) {
        self.set_harmony(id, None);
        self.set_animations(id, Animations::new());
        self.set_all(id, Values::new());
    }

    /// Stores the current values, and what they follow, in slot `slot` (1..=14).
    pub fn store_preset(&self, id: &str, slot: usize) {
        if !(1..=PRESETS).contains(&slot) {
            return;
        }
        let values = self.state.values(id);
        let value_of = |param: &Param| values.get(&param.name).cloned().unwrap_or_else(|| param.default.clone());
        let stored: Values = self.param_defs(id).iter().filter(|p| p.kind != ParamKind::Event).map(|p| (p.name.clone(), value_of(p))).collect();
        self.state.change(|state| state.clone().with_controls(id, |controls| controls.with_preset(PresetSlot(slot as u8), stored)));
    }

    /// Recalls slot `slot` (an empty slot does nothing).
    pub fn recall_preset(&self, id: &str, slot: usize) {
        if let Some(preset) = self.state.read(|state| state.controls(id).preset(PresetSlot(slot as u8)).cloned()) {
            self.set_harmony(id, preset.harmony);
            self.set_animations(id, preset.animations);
            self.set_all(id, preset.values);
        }
    }

    /// Randomizing leaves `name` as it is (`pinned`), or not.
    pub fn pin(&self, id: &str, name: &str, pinned: bool) {
        self.state.change(|state| state.clone().with_controls(id, |controls| controls.with_pinned(name, pinned)));
    }

    /// New values for the floats (with a range), colours (alpha kept) and points (with a range); not for those pinned.
    pub fn randomize(&self, id: &str) {
        let mut values = self.state.values(id);
        let pinned = self.state.read(|state| state.controls(id).clone());
        let rnd = || {
            // xorshift64
            let mut state = self.rng.lock();
            *state ^= *state << 13;
            *state ^= *state >> 7;
            *state ^= *state << 17;
            (*state >> 11) as f64 / (1u64 << 53) as f64
        };
        for param in self.own_params(id).into_iter().filter(|param| !pinned.is_pinned(&param.name)) {
            let value = match &param.kind {
                ParamKind::Float { min: Some(a), max: Some(b) } => ParamValue::Float(a + (b - a) * rnd()),
                ParamKind::Color => {
                    let alpha = values.get(&param.name).unwrap_or(&param.default).as_color().map_or(1.0, |c| c[3]);
                    ParamValue::Color([rnd(), rnd(), rnd(), alpha])
                }
                ParamKind::Point { min: Some(a), max: Some(b) } => ParamValue::Point([a[0] + (b[0] - a[0]) * rnd(), a[1] + (b[1] - a[1]) * rnd()]),
                _ => continue,
            };
            values.insert(param.name.clone(), value);
        }
        self.set_all(id, values);
    }
}
