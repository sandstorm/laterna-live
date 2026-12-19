//! Node animation tracks and the node matrix.

use super::*;
use crate::glm::{self};

impl Node {
    /// setAnim(path, name, anims): stored under the action name and played at once
    pub(super) fn set_anim(&mut self, path: AnimPath, name: &str, track: AnimTrack) {
        let idx = match self.anim_actions.iter().position(|(n, _)| n == name) {
            Some(i) => i,
            None => {
                self.anim_actions.push((name.to_string(), vec![]));
                self.anim_actions.len() - 1
            }
        };
        let paths = &mut self.anim_actions[idx].1;
        match paths.iter_mut().find(|(p, _)| *p == path) {
            Some(e) => e.1 = track.clone(),
            None => paths.push((path, track.clone())),
        }
        self.play_track(path, track);
    }

    pub(super) fn play_track(&mut self, path: AnimPath, track: AnimTrack) {
        match path {
            AnimPath::Translation => self.anim_trans = Some(track),
            AnimPath::Rotation => self.anim_rot = Some(track),
            AnimPath::Scale => self.anim_scale = Some(track),
            AnimPath::Weights => self.anim_weights = Some(track),
        }
    }

    /// setAnimAction(name): an empty or unknown name keeps what plays
    pub(super) fn set_anim_action(&mut self, name: &str) {
        if name.is_empty() {
            return;
        }
        let Some((_, paths)) = self.anim_actions.iter().find(|(n, _)| n == name) else { return };
        for (p, t) in paths.clone() {
            self.play_track(p, t);
        }
    }

    /// updateMatrix: translate, rotate (quaternion), scale; the glTF `matrix` is not used
    pub(super) fn update_matrix(&mut self, mesh: Option<usize>, num_meshes: usize) {
        let mut m = glm::identity();
        if let Some(t) = self.translation {
            m = glm::translate(&m, t);
        }
        if let Some(r) = self.rotation {
            m = glm::multiply(&m, &from_quat(r));
        }
        if let Some(s) = self.scale {
            m = glm::scale(&m, s);
        }
        self.mat = m;
        if let Some(i) = mesh {
            self.mesh = (i < num_meshes).then_some(i);
        }
    }
}
