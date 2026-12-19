//! A scene's values set: one, a colour by its hue, all at once; reset, presets, randomize.

use std::collections::BTreeMap;

use laterna_core::show::hue;
use laterna_core::show::state::{Follows, PRESETS, Values};
use laterna_source::{Param, ParamKind, ParamValue};

use super::controls::Controls;

impl Controls {
    /// Sets a control of the scene `id` (live wherever it runs). An event fires once and is not kept. A value that
    /// does not fit its control is refused (logged).
    pub fn set_param(&self, id: &str, name: &str, v: ParamValue) {
        let kind = self.param_defs(id).into_iter().find(|p| p.name == name).map(|p| p.kind);
        if let Some(k) = kind.as_ref().filter(|k| !v.fits(k)) {
            return log::warn!("{} {}: {} is no value for a control of kind {:?}", id, name, v.to_json(), k);
        }
        if kind != Some(ParamKind::Event) {
            self.state.change(|s| s.clone().with_value(id, name, v.clone()));
        }
        for s in self.sources.running(id) {
            s.set_param(name, self.for_source(v.clone()));
        }
    }

    /// Where the fader of each colour of `id` is (laterna-core's `hue`), as it is now: {name: 0..1}.
    pub fn hues(&self, id: &str) -> BTreeMap<String, f64> {
        let defs = self.own_params(id);
        if !defs.iter().any(|p| p.kind == ParamKind::Color) {
            return BTreeMap::new();
        }
        let (values, follows) = (self.state.values(id), self.follow_values(id));
        let set = self.hues.lock();
        let pos = |p: &Param| {
            let now = follows.get(&p.name).or(values.get(&p.name)).unwrap_or(&p.default).as_color()?;
            Some((p.name.clone(), hue::pos(now, set.get(&(id.to_string(), p.name.clone())))))
        };
        defs.iter().filter(|p| p.kind == ParamKind::Color).filter_map(pos).collect()
    }

    /// Moves the fader of the colour `name` to `pos` (0..1).
    pub fn set_hue(&self, id: &str, name: &str, pos: f64) {
        let Some(p) = self.own_params(id).into_iter().find(|p| p.name == name && p.kind == ParamKind::Color) else { return };
        let Some(now) = self.state.values(id).get(name).unwrap_or(&p.default).as_color() else { return };
        let key = (id.to_string(), name.to_string());
        let set = {
            let mut hues = self.hues.lock();
            let set = hue::moved(now, hues.get(&key), pos);
            hues.insert(key, set);
            set
        };
        self.set_param(id, name, set.value());
    }

    /// Sets all controls of `id` to `values`, the ones missing there to their defaults.
    pub(super) fn set_all(&self, id: &str, values: Values) {
        let defs = self.param_defs(id);
        let running = self.sources.running(id);
        for p in defs.iter().filter(|p| p.kind != ParamKind::Event) {
            let v = values.get(&p.name).cloned().unwrap_or_else(|| p.default.clone());
            for s in &running {
                s.set_param(&p.name, self.for_source(v.clone()));
            }
        }
        self.state.change(|s| s.clone().with_values(id, values));
    }

    /// Back to the defaults, nothing animated.
    pub fn reset(&self, id: &str) {
        self.set_follows(id, Follows::new());
        self.set_all(id, Values::new());
    }

    /// Stores the current values, and what they follow, in slot `k` (1..=14).
    pub fn store_preset(&self, id: &str, k: usize) {
        if !(1..=PRESETS).contains(&k) {
            return;
        }
        let values = self.state.values(id);
        let snap: Values = self.param_defs(id).iter().filter(|p| p.kind != ParamKind::Event).map(|p| (p.name.clone(), values.get(&p.name).cloned().unwrap_or_else(|| p.default.clone()))).collect();
        self.state.change(|s| s.clone().with_preset(id, k, snap));
    }

    /// Recalls slot `k` (an empty slot does nothing).
    pub fn recall_preset(&self, id: &str, k: usize) {
        if let Some((values, follows)) = self.state.read(|s| s.preset(id, k)) {
            self.set_follows(id, follows);
            self.set_all(id, values);
        }
    }

    /// New values for the floats (with a range), colours (alpha kept) and points (with a range).
    pub fn randomize(&self, id: &str) {
        let mut values = self.state.values(id);
        let rnd = || {
            let mut r = self.rng.lock();
            *r ^= *r << 13;
            *r ^= *r >> 7;
            *r ^= *r << 17;
            (*r >> 11) as f64 / (1u64 << 53) as f64
        };
        for p in self.own_params(id) {
            let v = match &p.kind {
                ParamKind::Float { min: Some(a), max: Some(b) } => ParamValue::Float(a + (b - a) * rnd()),
                ParamKind::Color => {
                    let alpha = values.get(&p.name).unwrap_or(&p.default).as_color().map_or(1.0, |c| c[3]);
                    ParamValue::Color([rnd(), rnd(), rnd(), alpha])
                }
                ParamKind::Point { min: Some(a), max: Some(b) } => ParamValue::Point([a[0] + (b[0] - a[0]) * rnd(), a[1] + (b[1] - a[1]) * rnd()]),
                _ => continue,
            };
            values.insert(p.name.clone(), v);
        }
        self.set_all(id, values);
    }
}
