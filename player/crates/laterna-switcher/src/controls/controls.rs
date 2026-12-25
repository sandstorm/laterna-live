//! `Controls`: the scenes' controls as their sources offer them, and every new source primed with the values set.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use laterna_show_types::ids::{ControlName, SceneId};
use laterna_core::api::command::SceneCommand;
use laterna_core::show::catalog::Catalog;
use laterna_show_types::controls::for_source;
use laterna_core::show::state::{AudioGain, SceneControls, State};
use laterna_source::{Param, ParamKind, ParamValue};
use parking_lot::Mutex;

use crate::playing::beat::Beat;
use crate::source::registry::SourceRegistry;
use crate::source::{AUDIO, SourceThread, Status};
use super::cached::Cached;

pub struct Controls {
    pub(super) catalog: Arc<Catalog>,
    pub(super) state: Arc<State>,
    pub(super) sources: Arc<SourceRegistry>,
    /// the show's beat and sound, which values can follow
    pub beat: Arc<Beat>,
    /// per scene: the controls its source offers (with the file's save time they were read for)
    pub(super) defs: Mutex<HashMap<SceneId, (Option<SystemTime>, Vec<Param>)>>,
    /// per scene: the scene file's save time
    pub(super) saved: Cached<Option<SystemTime>>,
    pub(super) rng: Mutex<u64>,
    /// per scene and control: the colour as its fader set it
    pub(super) hues: Mutex<HashMap<(SceneId, ControlName), laterna_show_types::colour::hue::Set>>,
}

impl Controls {
    /// Every new source of `sources` gets the values set and what they follow before its first frame.
    pub fn new(catalog: Arc<Catalog>, state: Arc<State>, sources: Arc<SourceRegistry>, beat: Arc<Beat>) -> Arc<Controls> {
        let rng = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
        let controls = Arc::new(Controls { catalog, state, sources, beat, defs: Default::default(), saved: Default::default(), rng: Mutex::new(rng), hues: Default::default() });
        let weak = Arc::downgrade(&controls);
        controls.sources.on_new(Box::new(move |scene, source| {
            if let Some(controls) = weak.upgrade() {
                controls.prime(scene, source);
            }
        }));
        controls
    }

    /// Carries out `command` on the controls of `scene`: kept in the state, sent to its running sources.
    pub fn command(&self, scene: &SceneId, command: SceneCommand) {
        match command {
            SceneCommand::SetValue { name, value } => self.set_param(scene, &name, value),
            SceneCommand::Hue { name, pos } => self.set_hue(scene, &name, pos),
            SceneCommand::SetAnimation { name, animation } => self.set_animation(scene, &name, animation),
            SceneCommand::CycleAnimation { name } => self.cycle_animation(scene, &name),
            SceneCommand::SetHarmony { harmony } => self.set_harmony(scene, harmony),
            SceneCommand::StorePreset { slot } => self.store_preset(scene, slot),
            SceneCommand::RecallPreset { slot } => self.recall_preset(scene, slot),
            SceneCommand::Reset => self.reset(scene),
            SceneCommand::Randomize => self.randomize(scene),
            SceneCommand::Pin { name, pinned } => self.pin(scene, &name, pinned),
        }
    }

    /// The controls of `scene` are kept as `change` makes them of what they are.
    pub(super) fn keep(&self, scene: &SceneId, change: impl FnOnce(SceneControls) -> SceneControls) {
        self.state.keep_controls(scene, change(self.state.controls(scene)));
    }

    /// The values set and what they follow, for a new source of `scene`.
    pub(super) fn prime(&self, scene: &SceneId, source: &SourceThread) {
        for (name, value) in self.state.values(scene) {
            source.set_param(&name, self.for_source(value));
        }
        source.set_animations(&self.beat, self.animations_of(scene));
        source.set_harmony(self.harmony(scene));
        source.set_audio_gain(self.audio_gain(scene));
    }

    /// How strongly `scene` hears the sound before its "audio" fader (its look's).
    fn audio_gain(&self, scene: &SceneId) -> AudioGain {
        self.state.read(|state| state.look(scene).audio_gain.unwrap_or_default())
    }

    /// The scene's look changed: where it runs, it hears the sound at its gain from the next frame on.
    pub fn look_changed(&self, scene: &SceneId) {
        for source in self.sources.running(scene) {
            source.set_audio_gain(self.audio_gain(scene));
        }
    }

    /// `value` as a source takes it (laterna-core's `for_source`: a file of the show's folder as its full path).
    pub(super) fn for_source(&self, value: ParamValue) -> ParamValue {
        for_source(self.catalog.root(), value)
    }

    /// The controls of `scene`: first, for every scene, how strongly the sound moves it; then its own.
    pub fn param_defs(&self, scene: &SceneId) -> Vec<Param> {
        let audio = Param { name: AUDIO.into(), label: "audio".into(), kind: ParamKind::Float { min: Some(0.0), max: Some(2.0) }, default: ParamValue::Float(1.0) };
        std::iter::once(audio).chain(self.own_params(scene)).collect()
    }

    /// The scene's own controls: what its running source offers, an ISF file's inputs, else none known yet (a cables
    /// patch's variables show once it ran).
    pub fn own_params(&self, scene: &SceneId) -> Vec<Param> {
        let Some(found) = self.catalog.find(scene) else { return vec![] };
        let saved = self.saved.get(scene, || self.sources.loader().stamp(&found.file));
        if let Some((read_for, params)) = self.defs.lock().get(scene) {
            if *read_for == saved {
                return params.clone();
            }
        }
        // a copy that has loaded knows (none is an answer too)
        let running = self.sources.running(scene).into_iter().find(|source| source.status() == Status::Ready).map(|source| source.params());
        let Some(params) = running.or_else(|| self.sources.loader().params(&found.file)) else { return vec![] };
        self.defs.lock().insert(scene.clone(), (saved, params.clone()));
        params
    }

    /// Whether the controls of `scene` are known (an ISF file's, or its source loaded once): none known means none.
    pub fn params_known(&self, scene: &SceneId) -> bool {
        self.defs.lock().contains_key(scene)
    }
}
