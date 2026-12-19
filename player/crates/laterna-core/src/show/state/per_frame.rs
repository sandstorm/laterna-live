//! What an ME needs from the state in every frame.

use std::collections::{HashMap, HashSet};

use crate::show::catalog::Scene;
use crate::show::config::Group;
use crate::show::brightness::Brightness;
use crate::show::settings::AutoRestart;
use super::ShowState;
use super::scene::{FrameRateCap, RenderScale, Role};

/// What an ME needs from the state in every frame, published as a new `Arc` when it changes (no lock in the frame
/// loop).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct PerFrame {
    caps: HashMap<String, FrameRateCap>,
    scales: HashMap<String, RenderScale>,
    auto_restart: HashMap<String, AutoRestart>,
    brightness: HashMap<String, Brightness>,
    /// the scenes whose role is key
    keys: HashSet<String>,
    /// every scene restarts on take (--auto-restart), not only keys
    auto_restart_all: AutoRestart,
}

impl ShowState {
    /// What an ME's frame loop reads from the state (`PerFrame`).
    pub fn per_frame(&self, auto_restart_all: AutoRestart) -> PerFrame {
        PerFrame {
            caps: copied(&self.cap),
            scales: copied(&self.scale),
            auto_restart: copied(&self.auto_restart),
            brightness: copied(&self.brightness),
            keys: self.roles.iter().filter(|(_, role)| **role == Role::Key).map(|(id, _)| id.clone()).collect(),
            auto_restart_all,
        }
    }
}

fn copied<T: Copy>(by_id: &std::collections::BTreeMap<String, T>) -> HashMap<String, T> {
    by_id.iter().map(|(id, value)| (id.clone(), *value)).collect()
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
}
