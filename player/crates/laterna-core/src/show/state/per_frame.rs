//! What an ME needs from the state in every frame.

use std::collections::{HashMap, HashSet};

use super::scene::{FrameRateCap, RenderScale, Role};
use super::ShowState;
use crate::show::catalog::Scene;
use crate::show::config::Group;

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
            caps: self.cap.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            scales: self.scale.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            restart: self.restart.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            brightness: self.brightness.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            keys: self.roles.iter().filter(|(_, r)| **r == Role::Key).map(|(k, _)| k.clone()).collect(),
            restart_backgrounds,
        }
    }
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
    pub fn restart(&self, e: &Scene, groups: &[Group]) -> bool {
        if let Some(b) = self.restart.get(&e.id) {
            return *b;
        }
        if let Some(b) = groups.get(e.group).and_then(|g| g.restart) {
            return b;
        }
        self.is_key(&e.id) || self.restart_backgrounds
    }
}
