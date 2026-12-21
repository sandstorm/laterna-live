//! `OperatorSettings`: what the operator set besides the MEs, and the controller and the displays the loop was told of.

use laterna_core::api::command::{MeId, SurfaceView};
use laterna_core::show::settings::{AlwaysOnTop, EditorReload, ShowMode};

/// The settings around the MEs, as the snapshot shows them.
pub(super) struct OperatorSettings {
    /// The ME the control surfaces act on (`ShowCommand::ActiveMe`): the first at the start.
    pub(super) active_me: MeId,
    /// Whether the installation can be changed (`ShowCommand::SetMode`); not at the start.
    pub(super) mode: ShowMode,
    /// Whether a save in the editor reloads the scene on program too (`ShowCommand::SetEditorReload`).
    pub(super) editor_reload: EditorReload,
    /// The multiview above other windows (`OutputCommand::SetAlwaysOnTop`).
    pub(super) always_on_top: AlwaysOnTop,
    /// The controller (APC Mini) as its thread last reported it (`InternalCommand::Surface`): its faders, picked up or not.
    pub(super) surface: SurfaceView,
    /// The displays plugged in, as the main thread last reported them (`InternalCommand::Displays`); empty until then.
    pub(super) displays: Vec<String>,
}
