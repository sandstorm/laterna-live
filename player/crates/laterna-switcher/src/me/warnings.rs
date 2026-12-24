//! What is wrong with an ME now, for its view (`MeView::warnings`): its outputs', its scenes' (crashed, hanging) and
//! a crash of its own code.

use laterna_core::show::ids::SceneId;
use super::me::Me;

impl Me {
    /// The ME's own code crashed: it goes on with the next frame, `MeView::warnings` has it for a while.
    pub(super) fn crash(&mut self, error: String) {
        if self.health.crashes() <= 1 {
            log::warn!("{}: {} (the ME goes on)", self.name, error);
        }
        self.health.crashed(error);
    }

    /// What is wrong now (MeView::warnings); a scene that crashed is noted once (`SourceRegistry`) (its button's dot), one
    /// that hangs or no longer hangs is logged.
    pub(super) fn warnings(&mut self) -> Vec<String> {
        let (crashed, stuck) = self.troubled_scenes();
        for (scene, error) in crashed.iter().filter(|(scene, _)| !self.health.noted.contains(scene)) {
            self.show.parts.sources.set_note(scene.as_str(), Some(error.clone()));
        }
        self.health.noted = crashed.iter().map(|(scene, _)| scene.clone()).collect();
        for scene in stuck.iter().filter(|scene| !self.health.stuck.contains(scene)) {
            log::warn!("{}: {}: hangs (a frame takes more than 3 s; its last frame stays, cue it again for a new copy)", self.name, scene);
        }
        for scene in self.health.stuck.iter().filter(|scene| !stuck.contains(scene)) {
            log::info!("{}: {}: no longer hangs", self.name, scene);
        }
        self.health.stuck = stuck;
        let mut warnings = self.outputs.warnings();
        warnings.extend(crashed.into_iter().map(|(scene, error)| format!("{}: {}; its last frame stays, cue it again for a new copy", scene, error)));
        warnings.extend(self.health.stuck.iter().map(|scene| format!("{}: hangs; its last frame stays, cue it again for a new copy", scene)));
        warnings.extend(self.health.own_crash());
        warnings
    }

    /// The scenes of this ME that crashed (with why) and those that hang, each once.
    fn troubled_scenes(&self) -> (Vec<(SceneId, String)>, Vec<SceneId>) {
        let mut crashed: Vec<(SceneId, String)> = vec![];
        let mut stuck: Vec<SceneId> = vec![];
        for source in self.sources() {
            if let Some(error) = source.error().filter(|_| !crashed.iter().any(|(scene, _)| *scene == source.name)) {
                crashed.push((source.name.clone(), error));
            }
            if source.stuck() && !stuck.contains(&source.name) {
                stuck.push(source.name.clone());
            }
        }
        (crashed, stuck)
    }
}
