//! Restart on take: a fresh copy of a scene that waits at its first frame for the take.

use std::sync::Arc;

use laterna_core::show::ids::SceneId;

use crate::source::{SourceThread, Status};

/// Restart on take: a fresh copy of a scene, loading in the background and then waiting at its first frame for
/// the take (PVW's scene, an off-air key's source).
#[derive(Default)]
pub struct RestartCopy {
    pub src: Option<Arc<SourceThread>>,
    /// the scene it was asked for
    pub(super) scene: Option<SceneId>,
}

/// What a take finds of a fresh copy.
pub enum Taken {
    /// loaded: started now, it replaces the running one
    Ready(Arc<SourceThread>),
    /// asked for, still loading
    NotYet,
    None,
}

impl RestartCopy {
    /// Asks for a fresh copy of `scene`; true when it was not asked for yet (then the caller loads it).
    pub fn want(&mut self, scene: &SceneId) -> bool {
        if self.scene.as_ref() == Some(scene) {
            return false;
        }
        self.src = None;
        self.scene = Some(scene.clone());
        true
    }

    pub fn clear(&mut self) {
        self.src = None;
        self.scene = None;
    }

    /// A loaded copy: kept when it is the one asked for.
    pub fn arrive(&mut self, s: Arc<SourceThread>) {
        if self.scene.as_ref() == Some(&s.name) {
            self.src = Some(s);
        }
    }

    /// The take of `scene`: its copy, started, if it is ready; nothing is asked for afterwards.
    pub fn take(&mut self, scene: &SceneId) -> Taken {
        let asked = self.scene.take().is_some_and(|asked| asked == *scene);
        match self.src.take().filter(|f| f.name == *scene && f.status() == Status::Ready) {
            Some(f) => {
                f.start();
                Taken::Ready(f)
            }
            None if asked => Taken::NotYet,
            None => Taken::None,
        }
    }
}
