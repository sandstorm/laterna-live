//! What is wrong with an ME now, for its view (`MeView::warnings`): its outputs', its scenes' (crashed, hanging) and
//! a crash of its own code.

use laterna_show_types::ids::SceneId;
use super::me::Me;

impl Me {
    /// The ME's own code crashed: it goes on with the next frame, `MeView::warnings` has it for a while.
    pub(super) fn crash(&mut self, error: String) {
        if self.health.crashes() <= 1 {
            log::warn!("{}: {} (the ME goes on)", self.name, error);
        }
        self.health.crashed(error);
    }

    /// The scenes that crashed or hang now, for `warnings`. One that crashed is noted once (`SourceRegistry`: its button's dot),
    /// one that hangs or no longer hangs is logged.
    pub(super) fn note_troubled_scenes(&mut self) {
        let (crashed, stuck) = self.troubled_scenes();
        for (scene, error) in crashed.iter().filter(|(scene, _)| !self.health.crashed_scenes.iter().any(|(noted, _)| noted == scene)) {
            self.show.reads.sources.set_note(scene, Some(error.clone()));
        }
        for scene in stuck.iter().filter(|scene| !self.health.stuck.contains(scene)) {
            log::warn!("{}: {}: hangs (a frame takes more than 3 s; its last frame stays, cue it again for a new copy)", self.name, scene);
        }
        for scene in self.health.stuck.iter().filter(|scene| !stuck.contains(scene)) {
            log::info!("{}: {}: no longer hangs", self.name, scene);
        }
        (self.health.crashed_scenes, self.health.stuck) = (crashed, stuck);
    }

    /// What is wrong now (`MeView::warnings`): the outputs, the scenes as last noted, the ME's own crash.
    pub(super) fn warnings(&self) -> Vec<String> {
        let mut warnings = self.outputs.warnings();
        warnings.extend(self.health.crashed_scenes.iter().map(|(scene, error)| format!("{}: {}; its last frame stays, cue it again for a new copy", scene, error)));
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
