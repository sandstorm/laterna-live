//! What an ME needs from the state in every frame.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::api::command::SceneId;
use crate::show::catalog::Scene;
use crate::show::config::Group;
use crate::show::brightness::Brightness;
use crate::show::palette::{KeepsColors, Palette};
use crate::show::settings::{AutoRestart, AutomixPicks};
use super::ShowState;
use super::scene_look::{FrameRateCap, RenderScale, Role, SceneLook};

/// What an ME needs from the state in every frame, published as a new `Arc` when it changes (no lock in the frame
/// loop).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct PerFrame {
    caps: HashMap<String, FrameRateCap>,
    scales: HashMap<String, RenderScale>,
    auto_restart: HashMap<String, AutoRestart>,
    automix: HashMap<String, AutomixPicks>,
    brightness: HashMap<String, Brightness>,
    /// per ME that keeps its colours: which
    palettes: HashMap<String, Arc<Palette>>,
    /// the MEs that will keep the colours of the next scene that has some
    waiting: HashSet<String>,
    /// the scenes whose role is key
    keys: HashSet<String>,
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
            brightness: self.on_air.iter().map(|(me, on_air)| (me.0.clone(), on_air.brightness)).collect(),
            palettes: self.on_air.iter().filter_map(|(me, on_air)| Some((me.0.clone(), Arc::new(on_air.palette.clone().filter(|palette| !palette.is_waiting())?)))).collect(),
            waiting: self.on_air.iter().filter(|(_, on_air)| on_air.palette.as_ref().is_some_and(Palette::is_waiting)).map(|(me, _)| me.0.clone()).collect(),
            keys: looks.iter().filter(|(_, look)| look.role == Role::Key).map(|(id, _)| id.0.clone()).collect(),
            auto_restart_all,
        }
    }
}

/// One setting of the looks that have it, by scene.
fn by_scene<T>(looks: &BTreeMap<SceneId, SceneLook>, field: fn(&SceneLook) -> Option<T>) -> HashMap<String, T> {
    looks.iter().filter_map(|(id, look)| Some((id.0.clone(), field(look)?))).collect()
}

impl PerFrame {
    pub fn cap(&self, id: &str) -> FrameRateCap {
        self.caps.get(id).copied().unwrap_or_default()
    }

    pub fn scale(&self, id: &str) -> RenderScale {
        self.scales.get(id).copied().unwrap_or_default()
    }

    pub fn brightness(&self, me: &str) -> Brightness {
        self.brightness.get(me).copied().unwrap_or_default()
    }

    /// The colours the ME keeps (None: each scene in its own).
    pub fn palette(&self, me: &str) -> Option<&Arc<Palette>> {
        self.palettes.get(me)
    }

    pub fn keeps_colors(&self, me: &str) -> KeepsColors {
        match (self.palettes.contains_key(me), self.waiting.contains(me)) {
            (true, _) => KeepsColors::On,
            (_, true) => KeepsColors::Waiting,
            _ => KeepsColors::Off,
        }
    }

    /// The scene's role is key.
    pub fn is_key(&self, id: &str) -> bool {
        self.keys.contains(id)
    }

    /// The scene waits at its first frame until it goes on air: set per scene, else its group's, else for keys
    /// (and for every scene with `auto_restart_all`).
    pub fn auto_restart(&self, scene: &Scene, groups: &[Group]) -> AutoRestart {
        if let Some(restart) = self.auto_restart.get(&scene.id) {
            return *restart;
        }
        if let Some(restart) = groups.get(scene.group).and_then(|group| group.auto_restart) {
            return restart;
        }
        AutoRestart(self.is_key(&scene.id) || self.auto_restart_all.0)
    }

    /// Automix may pick the scene.
    pub fn automix(&self, id: &str) -> AutomixPicks {
        self.automix.get(id).copied().unwrap_or_default()
    }
}
