//! `OperatorSettings`: what the operator set besides the MEs, and the controller and the displays the loop was told of.

use std::time::Instant;

use laterna_core::api::command::{MeId, SceneId, SurfaceView, EDITED_FOR};
use laterna_core::show::settings::{EditorReload, ShowMode};

/// The settings around the MEs, as the snapshot shows them.
pub(super) struct OperatorSettings {
    /// The ME the control surfaces act on (`ShowCommand::ActiveMe`): the first at the start.
    pub(super) active_me: MeId,
    /// Whether the installation can be changed (`ShowCommand::SetMode`); not at the start.
    pub(super) mode: ShowMode,
    /// Whether a save in the editor reloads the scene on program too (`ShowCommand::SetEditorReload`).
    pub(super) editor_reload: EditorReload,
    /// The timeline open in an editor, and when that was said last (`ShowCommand::EditTimeline`).
    pub(super) edited_timeline: Option<(SceneId, Instant)>,
    /// The controller (APC Mini) as its thread last reported it (`InternalCommand::Surface`): its faders, picked up or not.
    pub(super) surface: SurfaceView,
    /// The displays plugged in, as the main thread last reported them (`InternalCommand::Displays`); empty until then.
    pub(super) displays: Vec<String>,
}

impl OperatorSettings {
    /// The timeline open in an editor at `now`: an editor that is gone said nothing for a while.
    pub(super) fn edited_timeline(&self, now: Instant) -> Option<SceneId> {
        let (scene, said) = self.edited_timeline.as_ref()?;
        (now.duration_since(*said) < EDITED_FOR).then(|| scene.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_that_is_gone_is_forgotten() {
        let said = Instant::now();
        let edited_timeline = Some((SceneId::from("g/evening"), said));
        let operator = OperatorSettings { active_me: MeId(0), mode: Default::default(), editor_reload: Default::default(), edited_timeline, surface: Default::default(), displays: vec![] };
        assert_eq!(operator.edited_timeline(said), Some("g/evening".into()));
        assert_eq!(operator.edited_timeline(said + EDITED_FOR), None);
    }
}
