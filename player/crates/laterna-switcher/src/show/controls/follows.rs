//! What a scene's values follow (the beat, the sound), kept, cycled, and handed to its running sources.

use std::sync::Arc;

use laterna_core::api::command::BeatCommand;
use laterna_core::show::state::{Curve, Each, Ends, Follow, Follows, Signal, Values};
use laterna_source::{Param, ParamKind};

use crate::show::beat::follow_value;
use crate::source::AUDIO;
use super::controls::Controls;

/// Whether `name` (one of `defs`, else not known yet) can follow `a`: a number between numbers, a colour between colours.
fn fits(defs: &[Param], name: &str, a: &Follow) -> bool {
    defs.iter().find(|p| p.name == name).is_none_or(|p| matches!((&p.kind, a.ends), (ParamKind::Float { .. }, Ends::Numbers(..)) | (ParamKind::Color, Ends::Colors(..))))
}

impl Controls {
    /// What the values of a source follow; only of controls that are numbers or colours, with ends of their kind.
    pub(super) fn follows_of(&self, id: &str) -> crate::source::Follows {
        let defs = self.param_defs(id);
        Arc::new(self.state.follows(id).into_iter().filter(|(n, a)| fits(&defs, n, a)).collect())
    }

    /// The values of `id` that follow something, as they are now.
    pub fn follow_values(&self, id: &str) -> Values {
        let now = self.beat.now(self.beat.time());
        let level = self.state.values(id).get(AUDIO).and_then(|v| v.as_f64()).unwrap_or(1.0);
        self.follows_of(id).iter().map(|(n, a)| (n.clone(), follow_value(a, n, &now, level))).collect()
    }

    pub(super) fn set_follows(&self, id: &str, follows: Follows) {
        self.state.change(|s| s.clone().with_follows(id, follows));
        let a = self.follows_of(id);
        for s in self.sources.running(id) {
            s.set_follows(&self.beat, a.clone());
        }
    }

    /// The value `name` follows `to` from now on (None: fixed again, at what it was set to). A follow whose ends do
    /// not fit the control is refused (logged).
    pub fn set_follow(&self, id: &str, name: &str, to: Option<Follow>) {
        if let Some(a) = to.filter(|a| !fits(&self.param_defs(id), name, a)) {
            return log::warn!("{} {}: cannot follow {} (its ends are not of the control's kind)", id, name, a.to_json());
        }
        let mut all = self.state.follows(id);
        // what it followed is kept, one per mode, for `next_anim`
        if let Some(old) = all.remove(name).filter(|old| Some(old.mode()) != to.map(|a| a.mode())) {
            self.state.change(|s| s.clone().with_kept_follow(id, name, old));
        }
        if let Some(a) = to {
            all.insert(name.to_string(), a);
        }
        self.set_follows(id, all);
        if to.is_none() {
            let fixed = self.state.values(id).get(name).cloned().or_else(|| self.param_defs(id).into_iter().find(|p| p.name == name).map(|p| p.default));
            if let Some(v) = fixed {
                for s in self.sources.running(id) {
                    s.set_param(name, self.for_source(v.clone()));
                }
            }
        }
    }

    /// The button over a fader: fixed, then with the beat, then with the sound, then fixed again. Beat and sound as they
    /// were last for this value, else: a number goes up and down over 4 beats, or with the level of the bass, between its
    /// value and the farther end of its range; a colour is another one on each beat, or at each hit of the bass.
    pub fn next_anim(&self, id: &str, name: &str) {
        let now = self.state.follows(id).get(name).copied();
        let mode = match now.map(|a| a.mode()) {
            None => "beat",
            Some("beat") => "audio",
            Some(_) => return self.set_follow(id, name, None),
        };
        if let Some(last) = self.state.read(|s| s.kept_follows(id, name)).get(mode).copied() {
            return self.set_follow(id, name, Some(last));
        }
        let Some(p) = self.own_params(id).into_iter().find(|p| p.name == name) else { return };
        let value = self.state.values(id).get(name).cloned().unwrap_or_else(|| p.default.clone());
        let color = p.kind == ParamKind::Color;
        let ends = match (now, &p.kind) {
            // the ends it has
            (Some(a), _) => a.ends,
            (None, ParamKind::Color) => {
                let Some(c) = value.as_color() else { return };
                Ends::Colors(c, [1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]])
            }
            (None, ParamKind::Float { min: Some(min), max: Some(max) }) => {
                let v = value.as_f64().unwrap_or(*min);
                Ends::Numbers(v, if max - v >= v - min { *max } else { *min })
            }
            _ => return,
        };
        const BASS: usize = 0;
        let signal = match (mode, color) {
            ("beat", false) => Signal::Beat { curve: Curve::Sine, beats: 4.0 },
            ("beat", true) => Signal::Beat { curve: Curve::RandomColor, beats: 1.0 },
            (_, false) => Signal::Level(BASS),
            (_, true) => Signal::Hits { band: BASS, each: Each::RandomColor },
        };
        self.set_follow(id, name, Some(Follow { signal, ends, soft: false }));
    }

    /// A command to the beat; its settings are kept.
    pub fn beat(&self, c: BeatCommand) {
        if let Some(b) = self.beat.command(c) {
            self.state.change(|s| s.clone().with_beat(b));
        }
    }
}
