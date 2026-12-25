//! `Reported`: what the show's other parts last told the loop, for the snapshot: the controllers, the displays, a render.

use std::sync::Arc;

use laterna_core::api::command::ControllerView;
use laterna_core::api::render_job::RenderJobView;
use laterna_core::api::speed_editor::{SpeedEditorHolder, SpeedEditorInput};

/// Nothing of it at the start.
#[derive(Default)]
pub(super) struct Reported {
    /// The controller (APC Mini) as its thread last reported it (`InternalCommand::Controller`): its faders, picked up or not.
    pub(super) controller: ControllerView,
    /// The Speed Editor as its thread last reported it (`InternalCommand::SpeedEditor`).
    pub(super) speed_editor_input: SpeedEditorInput,
    /// The page that edits with it, and its lights (`ShowCommand::SpeedEditorLights`).
    pub(super) speed_editor: SpeedEditorHolder,
    /// The displays plugged in, as the main thread last reported them (`InternalCommand::Displays`); empty until then.
    pub(super) displays: Vec<String>,
    /// The render started from Setup, as it last said (`InternalCommand::RenderJob`).
    pub(super) render_job: Option<Arc<RenderJobView>>,
}
