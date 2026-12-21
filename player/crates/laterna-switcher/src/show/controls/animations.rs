//! What moves a scene's values (the beat, the sound): animations kept, cycled, and handed to its running sources.

use std::sync::Arc;

use laterna_core::api::command::BeatCommand;
use laterna_core::show::palette::Palette;
use laterna_core::show::state::{Curve, Each, Ends, Animation, Animations, Signal, Values};
use laterna_source::{Param, ParamKind, ParamValue};

use crate::show::beat::animation_value;
use crate::source::AUDIO;
use super::controls::Controls;

/// Whether `name` (one of `defs`, else not known yet) can be moved by `animation`: a number between numbers, a colour between
/// colours.
fn fits(defs: &[Param], name: &str, animation: &Animation) -> bool {
    let fits_kind = |param: &Param| matches!((&param.kind, animation.ends), (ParamKind::Float { .. }, Ends::Numbers(..)) | (ParamKind::Color, Ends::Colors(..)));
    defs.iter().find(|param| param.name == name).is_none_or(fits_kind)
}

impl Controls {
    /// What the values of a source follow; only of controls that are numbers or colours, with ends of their kind.
    pub(super) fn animations_of(&self, id: &str) -> crate::source::Animations {
        let defs = self.param_defs(id);
        Arc::new(self.state.animations(id).into_iter().filter(|(name, animation)| fits(&defs, name, animation)).collect())
    }

    /// The values of `id` that are not as they are set, as they are now: those that follow something, the colours connected
    /// to its main one, or all its colours in the `palette` its ME keeps.
    pub fn animation_values(&self, id: &str, palette: Option<&Palette>) -> Values {
        let now = self.beat.now(self.beat.time());
        let level = self.state.values(id).get(AUDIO).and_then(|value| value.as_f64()).unwrap_or(1.0);
        let moving: Vec<_> = self.animations_of(id).iter().map(|(name, animation)| (name.clone(), animation_value(animation, name, &now, level))).collect();
        let colors = match (palette, self.harmony(id)) {
            (Some(palette), _) => palette.applied(&self.color_wheel(id), &palette.moving(|animation, name, level| animation_value(animation, name, &now, level))),
            (None, Some(harmony)) => self.color_wheel(id).connected(harmony, &moving),
            (None, None) => vec![],
        };
        moving.into_iter().chain(colors).collect()
    }

    pub(super) fn set_animations(&self, id: &str, animations: Animations) {
        self.state.change(|state| state.clone().with_controls(id, |controls| controls.with_animations(animations)));
        let fitting = self.animations_of(id);
        for source in self.sources.running(id) {
            source.set_animations(&self.beat, fitting.clone());
        }
    }

    /// The value `name` follows `to` from now on (None: fixed again, at what it was set to). An animation whose ends do
    /// not fit the control is refused (logged).
    pub fn set_animation(&self, id: &str, name: &str, to: Option<Animation>) {
        if let Some(animation) = to.filter(|animation| !fits(&self.param_defs(id), name, animation)) {
            return log::warn!("{} {}: cannot follow {} (its ends are not of the control's kind)", id, name, serde_json::to_string(&animation).unwrap_or_default());
        }
        let mut all = self.state.animations(id);
        // what it followed is kept, one per mode, for `cycle_animation`
        if let Some(old) = all.remove(name).filter(|old| Some(old.mode()) != to.map(|animation| animation.mode())) {
            self.state.change(|state| state.clone().with_controls(id, |controls| controls.with_last_animation(name, old)));
        }
        if let Some(animation) = to {
            all.insert(name.to_string(), animation);
        }
        self.set_animations(id, all);
        if to.is_none() {
            self.fix(id, name);
        }
    }

    /// The running sources of `id` get the value `name` was set to (or its default) again.
    fn fix(&self, id: &str, name: &str) {
        let set = self.state.values(id).get(name).cloned();
        let Some(value) = set.or_else(|| self.param_defs(id).into_iter().find(|p| p.name == name).map(|p| p.default)) else { return };
        for source in self.sources.running(id) {
            source.set_param(name, self.for_source(value.clone()));
        }
    }

    /// The button over a fader: fixed, then with the beat, then with the sound, then fixed again. Beat and sound as they
    /// were last for this value, else as `first_ends` and `first_signal` make them.
    pub fn cycle_animation(&self, id: &str, name: &str) {
        let now = self.state.animations(id).get(name).copied();
        let value = self.state.values(id).get(name).cloned();
        if let Some(next) = self.next_animation(id, name, now, value) {
            self.set_animation(id, name, next);
        }
    }

    /// What follows on `now` when the button over the fader of `name` is tapped (`value`: what it is set to, None: its
    /// default). None: it cannot follow anything.
    pub(super) fn next_animation(&self, id: &str, name: &str, now: Option<Animation>, value: Option<ParamValue>) -> Option<Option<Animation>> {
        let mode = match now.map(|animation| animation.mode()) {
            None => "beat",
            Some("beat") => "audio",
            Some(_) => return Some(None),
        };
        if let Some(last) = self.state.read(|state| state.controls(id).last_animations(name)).get(mode).copied() {
            return Some(Some(last));
        }
        let param = self.own_params(id).into_iter().find(|p| p.name == name)?;
        let value = value.unwrap_or_else(|| param.default.clone());
        // the ends it has, else from its value
        let ends = now.map(|animation| animation.ends).or_else(|| first_ends(&param.kind, &value))?;
        let signal = first_signal(mode, param.kind == ParamKind::Color);
        Some(Some(Animation { signal, ends, soft: false }))
    }

    /// A command to the beat; its settings are kept.
    pub fn beat(&self, command: BeatCommand) {
        if let Some(settings) = self.beat.command(command) {
            self.state.change(|state| state.clone().with_beat(settings));
        }
    }
}

/// The ends of a value that follows something for the first time: a number goes between its value and the farther
/// end of its range, a colour between itself and its opposite (None: neither, or a number without a range).
fn first_ends(kind: &ParamKind, value: &ParamValue) -> Option<Ends> {
    match kind {
        ParamKind::Color => {
            let c = value.as_color()?;
            Some(Ends::Colors(c, [1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]]))
        }
        ParamKind::Float { min: Some(min), max: Some(max) } => {
            let v = value.as_f64().unwrap_or(*min);
            Some(Ends::Numbers(v, if max - v >= v - min { *max } else { *min }))
        }
        _ => None,
    }
}

/// What a value follows the first time in `mode`: a number goes up and down over 4 beats, or with the level of the
/// bass; a colour is another one on each beat, or at each hit of the bass.
fn first_signal(mode: &str, color: bool) -> Signal {
    const BASS: usize = 0;
    match (mode, color) {
        ("beat", false) => Signal::Beat { curve: Curve::Sine, beats: 4.0 },
        ("beat", true) => Signal::Beat { curve: Curve::RandomColor, beats: 1.0 },
        (_, false) => Signal::Level(BASS),
        (_, true) => Signal::Hits { band: BASS, each: Each::RandomColor },
    }
}
