//! `OperatorSettings`: what the operator set besides the MEs, and the controller and the displays the loop was told of.

use std::time::Instant;

use laterna_core::api::command::{EditedView, ControllerView, EDITED_FOR};
use laterna_core::show::ids::{MeId, SceneId};
use laterna_core::api::speed_editor::{SpeedEditorHolder, SpeedEditorInput};
use laterna_core::show::settings::{EditorReload, ShowMode};

/// The settings around the MEs, as the snapshot shows them.
pub(super) struct OperatorSettings {
    /// The ME the control surfaces act on (`ShowCommand::ActiveMe`): the first at the start.
    pub(super) active_me: MeId,
    /// Whether the installation can be changed (`ShowCommand::SetMode`); not at the start.
    pub(super) mode: ShowMode,
    /// Whether a save in the editor reloads the scene on program too (`ShowCommand::SetEditorReload`).
    pub(super) editor_reload: EditorReload,
    /// The timeline open in an editor, what the multiview shows for it, and when that was said last (`ShowCommand::EditTimeline`).
    pub(super) edited_timeline: Option<(SceneId, EditedView, Instant)>,
    /// The controller (APC Mini) as its thread last reported it (`InternalCommand::Controller`): its faders, picked up or not.
    pub(super) controller: ControllerView,
    /// The Speed Editor as its thread last reported it (`InternalCommand::SpeedEditor`).
    pub(super) speed_editor_input: SpeedEditorInput,
    /// The page that edits with it, and its lights (`ShowCommand::SpeedEditorLights`).
    pub(super) speed_editor: SpeedEditorHolder,
    /// The displays plugged in, as the main thread last reported them (`InternalCommand::Displays`); empty until then.
    pub(super) displays: Vec<String>,
    /// The render started from Setup, as it last said (`InternalCommand::RenderJob`).
    pub(super) render_job: Option<std::sync::Arc<laterna_core::api::render_job::RenderJobView>>,
}

impl OperatorSettings {
    /// The timeline open in an editor at `now`: an editor that is gone said nothing for a while.
    pub(super) fn edited_timeline(&self, now: Instant) -> Option<SceneId> {
        let (scene, _, said) = self.edited_timeline.as_ref()?;
        (now.duration_since(*said) < EDITED_FOR).then(|| scene.clone())
    }

    /// What the multiview shows for the timeline edited at `now`.
    pub(super) fn edited_view(&self, now: Instant) -> EditedView {
        match &self.edited_timeline {
            Some((_, view, said)) if now.duration_since(*said) < EDITED_FOR => *view,
            _ => EditedView::default(),
        }
    }

    /// An editor has `scene` open at `now`. Another one that holds stays: two devices on two timelines would make the multiview
    /// change its layout every second.
    pub(super) fn edit_timeline(&mut self, scene: SceneId, view: EditedView, now: Instant) {
        if self.edited_timeline(now).is_none_or(|held| held == scene) {
            self.edited_timeline = Some((scene, view, now));
        }
    }

    /// The editor of `scene` closed it; another timeline's stays.
    pub(super) fn close_timeline(&mut self, scene: &SceneId) {
        if self.edited_timeline.as_ref().is_some_and(|(held, ..)| held == scene) {
            self.edited_timeline = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_that_is_gone_is_forgotten() {
        let said = Instant::now();
        let edited_timeline = Some((SceneId::from("g/evening"), EditedView::Tiles, said));
        let operator = OperatorSettings { active_me: MeId(0), mode: Default::default(), editor_reload: Default::default(), edited_timeline, controller: Default::default(), displays: vec![], speed_editor_input: Default::default(), speed_editor: Default::default(), render_job: None };
        assert_eq!((operator.edited_timeline(said), operator.edited_view(said)), (Some("g/evening".into()), EditedView::Tiles));
        assert_eq!((operator.edited_timeline(said + EDITED_FOR), operator.edited_view(said + EDITED_FOR)), (None, EditedView::Timeline));
    }

    #[test]
    fn the_first_editor_holds_until_it_closes_or_is_gone() {
        let said = Instant::now();
        let mut operator = OperatorSettings { active_me: MeId(0), render_job: Default::default(), mode: Default::default(), editor_reload: Default::default(), edited_timeline: None, controller: Default::default(), displays: vec![], speed_editor_input: Default::default(), speed_editor: Default::default() };
        let (evening, morning) = (SceneId::from("g/evening"), SceneId::from("g/morning"));
        operator.edit_timeline(evening.clone(), EditedView::Timeline, said);
        operator.edit_timeline(morning.clone(), EditedView::Timeline, said);
        operator.close_timeline(&morning);
        assert_eq!(operator.edited_timeline(said), Some(evening.clone()), "another device waits, and closes only its own");
        operator.edit_timeline(morning.clone(), EditedView::Timeline, said + EDITED_FOR);
        assert_eq!(operator.edited_timeline(said + EDITED_FOR), Some(morning.clone()), "the first said nothing more");
        operator.close_timeline(&morning);
        assert_eq!(operator.edited_timeline(said + EDITED_FOR), None);
    }
}
