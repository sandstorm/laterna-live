//! What an ME, and a timeline's track, read of the state in every frame.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use laterna_show_types::ids::{MeName, SceneId};
use crate::show::catalog::Scene;
use crate::show::config::Group;
use laterna_show_mixing::Brightness;
use laterna_show_types::palette::{KeepsColors, Palette};
use crate::show::settings::{AutoRestart, AutomixPicks};
use super::buttons::{Buttons, Row};
use super::ShowState;
use super::scene_look::{AudioGain, FrameRateCap, RenderScale, Role, SceneLook};

/// What an ME needs from the state in every frame, published as a new `Arc` when it changes (no lock in the frame
/// loop).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct PerFrame {
    caps: HashMap<SceneId, FrameRateCap>,
    scales: HashMap<SceneId, RenderScale>,
    auto_restart: HashMap<SceneId, AutoRestart>,
    automix: HashMap<SceneId, AutomixPicks>,
    audio_gains: HashMap<SceneId, AudioGain>,
    buttons: Buttons,
    brightness: HashMap<MeName, Brightness>,
    /// per ME that keeps its colours: which
    palettes: HashMap<MeName, Arc<Palette>>,
    /// the MEs that will keep the colours of the next scene that has some
    waiting: HashSet<MeName>,
    /// the scenes whose role is key
    keys: HashSet<SceneId>,
    /// every scene restarts on take (--auto-restart), not only keys
    auto_restart_all: AutoRestart,
}

impl ShowState {
    /// What an ME's frame loop reads from the state (`PerFrame`).
    pub fn per_frame(&self, auto_restart_all: AutoRestart) -> PerFrame {
        let looks = &self.scenes;
        PerFrame {
            caps: by_scene(looks, |look| look.frame_rate_cap),
            scales: by_scene(looks, |look| look.render_scale),
            auto_restart: by_scene(looks, |look| look.auto_restart),
            automix: by_scene(looks, |look| look.automix),
            audio_gains: by_scene(looks, |look| look.audio_gain),
            buttons: self.arrangement.buttons.clone(),
            brightness: self.on_air.iter().map(|(me, on_air)| (me.clone(), on_air.brightness)).collect(),
            palettes: self.on_air.iter().filter_map(|(me, on_air)| Some((me.clone(), Arc::new(on_air.palette.clone().filter(|palette| !palette.is_waiting())?)))).collect(),
            waiting: self.on_air.iter().filter(|(_, on_air)| on_air.palette.as_ref().is_some_and(Palette::is_waiting)).map(|(me, _)| me.clone()).collect(),
            keys: looks.iter().filter(|(_, look)| look.role == Role::Key).map(|(id, _)| id.clone()).collect(),
            auto_restart_all,
        }
    }
}

/// One setting of the looks that have it, by scene.
fn by_scene<T>(looks: &BTreeMap<SceneId, SceneLook>, field: fn(&SceneLook) -> Option<T>) -> HashMap<SceneId, T> {
    looks.iter().filter_map(|(id, look)| Some((id.clone(), field(look)?))).collect()
}

impl PerFrame {
    pub fn cap(&self, scene: &SceneId) -> FrameRateCap {
        self.caps.get(scene).copied().unwrap_or_default()
    }

    pub fn scale(&self, scene: &SceneId) -> RenderScale {
        self.scales.get(scene).copied().unwrap_or_default()
    }

    pub fn brightness(&self, me: &MeName) -> Brightness {
        self.brightness.get(me).copied().unwrap_or_default()
    }

    /// The colours the ME keeps (None: each scene in its own).
    pub fn palette(&self, me: &MeName) -> Option<&Arc<Palette>> {
        self.palettes.get(me)
    }

    pub fn keeps_colors(&self, me: &MeName) -> KeepsColors {
        match (self.palettes.contains_key(me), self.waiting.contains(me)) {
            (true, _) => KeepsColors::On,
            (_, true) => KeepsColors::Waiting,
            _ => KeepsColors::Off,
        }
    }

    /// The scene's role is key.
    pub fn is_key(&self, scene: &SceneId) -> bool {
        self.keys.contains(scene)
    }

    /// The scene waits at its first frame until it goes on air: as set for it, else as it usually does.
    pub fn auto_restart(&self, scene: &Scene, groups: &[Group]) -> AutoRestart {
        self.auto_restart.get(&scene.id).copied().unwrap_or_else(|| self.usually_restarts(scene, groups))
    }

    /// What `auto_restart` is while nothing is set for the scene: its group's, else for keys (and for every scene with
    /// `auto_restart_all`).
    pub fn usually_restarts(&self, scene: &Scene, groups: &[Group]) -> AutoRestart {
        let of_group = groups.get(scene.group).and_then(|group| group.auto_restart);
        of_group.unwrap_or(AutoRestart(self.is_key(&scene.id) || self.auto_restart_all.0))
    }

    pub fn audio_gain(&self, scene: &SceneId) -> AudioGain {
        self.audio_gains.get(scene).copied().unwrap_or_default()
    }

    /// Whether `scene` has a button on `row` of ME `me`.
    pub fn visible(&self, me: &MeName, row: Row, scene: &SceneId) -> bool {
        let role = if self.is_key(scene) { Role::Key } else { Role::Background };
        self.buttons.shown(me, row, scene, role)
    }

    /// Automix may pick the scene.
    pub fn automix(&self, scene: &SceneId) -> AutomixPicks {
        self.automix.get(scene).copied().unwrap_or_default()
    }
}
