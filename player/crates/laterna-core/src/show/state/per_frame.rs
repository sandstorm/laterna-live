//! What an ME needs from the state in every frame.

use std::collections::{HashMap, HashSet};

use crate::show::catalog::Scene;
use crate::show::config::Group;
use super::ShowState;
use super::scene::{FrameRateCap, RenderScale, Role};

/// What an ME needs from the state in every frame, published as a new `Arc` when it changes (no lock in the frame
/// loop).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct PerFrame {
    caps: HashMap<String, FrameRateCap>,
    scales: HashMap<String, RenderScale>,
    restart: HashMap<String, bool>,
    brightness: HashMap<String, f64>,
    /// the scenes whose role is key
    keys: HashSet<String>,
    /// backgrounds restart on take too (keys do by default)
    restart_backgrounds: bool,
}

impl ShowState {
    /// What an ME's frame loop reads from the state (`PerFrame`).
    pub fn per_frame(&self, restart_backgrounds: bool) -> PerFrame {
        PerFrame {
            caps: copied(&self.cap),
            scales: copied(&self.scale),
            restart: copied(&self.restart),
            brightness: copied(&self.brightness),
            keys: self.roles.iter().filter(|(_, role)| **role == Role::Key).map(|(id, _)| id.clone()).collect(),
            restart_backgrounds,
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

    pub fn brightness(&self, me: &str) -> f64 {
        self.brightness.get(me).copied().unwrap_or(1.0)
    }

    /// The scene's role is key.
    pub fn is_key(&self, id: &str) -> bool {
        self.keys.contains(id)
    }

    /// The scene waits at its first frame until it goes on air: set per scene, else its group's, else for keys
    /// (and for backgrounds with `restart_backgrounds`).
    pub fn restart(&self, scene: &Scene, groups: &[Group]) -> bool {
        if let Some(restart) = self.restart.get(&scene.id) {
            return *restart;
        }
        if let Some(restart) = groups.get(scene.group).and_then(|group| group.restart) {
            return restart;
        }
        self.is_key(&scene.id) || self.restart_backgrounds
    }
}
