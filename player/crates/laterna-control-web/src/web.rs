//! `Web`: what every request works with (the show's handle, the images, the page), and what the UI asks of the
//! show: the state as JSON, commands sent, a routing or a step of the DeckLink setup asked and its answer awaited.

use std::sync::Arc;

use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{Command, OutputCommand, RouteAnswer, WizardRequest};
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::Snapshot;
use parking_lot::Mutex;

use crate::ask;
use crate::images::ImageLibrary;
use crate::messages::{Reply, RoutingReply, RoutingRequest, ServerMessage};
use crate::ui_state::{self, StateJson, WizardState};
use crate::Config;

/// What every request works with.
pub(crate) struct Web {
    pub(crate) config: Config,
    pub(crate) show: SwitcherHandle,
    pub(crate) images: ImageLibrary,
    /// the page with its socket's port and the PIN in it
    pub(crate) page: String,
    pub(crate) build: String,
    /// the state's JSON as last built, and the snapshot it is of: every open UI gets the same one
    pub(crate) built: Mutex<Option<(Arc<Snapshot>, Arc<StateJson>)>>,
}

impl Web {
    /// The state as JSON, built once per snapshot however many UIs are open.
    pub(crate) fn state(&self) -> Arc<StateJson> {
        let snapshot = self.show.snapshot();
        // held during the build: another UI waits for this one instead of building its own
        let mut built = self.built.lock();
        if let Some((_, state)) = built.as_ref().filter(|(built_of, _)| Arc::ptr_eq(built_of, &snapshot)) {
            return state.clone();
        }
        let extra = ui_state::Extra { editor: self.config.editor.is_some(), images: &self.images, build: &self.build };
        let state = Arc::new(StateJson::of(&ui_state::state(&snapshot, &extra)));
        *built = Some((snapshot, state.clone()));
        state
    }

    /// GET /api/state: the same as a socket's first message.
    pub(crate) fn first_message(&self) -> ServerMessage {
        ServerMessage::State { parts: self.state().whole() }
    }

    /// Commands from the UI, sent in their order (none when one of them is wrong); what it says back matters only
    /// for an error.
    pub(crate) fn send(&self, commands: Result<Vec<Command>, String>) -> Reply {
        Reply::of(commands.map(|commands| commands.into_iter().for_each(|command| self.show.send(command))))
    }

    /// POST /api/retry: the outputs that failed tried again.
    pub(crate) fn retry(&self) -> Reply {
        let retried = ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Retry(id)), |s| s.answers.retry.as_ref()).and_then(|(answer, _)| answer);
        Reply::of(retried)
    }

    /// POST /api/outputs: a routing.
    pub(crate) fn set_outputs(&self, routing: Result<RoutingRequest, String>) -> RoutingReply {
        let failed = |e| RoutingReply { ok: false, error: Some(e), saved: None, partly: None, restarts: None };
        let request = match routing.map(RoutingRequest::request) {
            Ok(request) => request,
            Err(e) => return failed(e),
        };
        match ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Route { id, request }), |s| s.answers.route.as_ref()).map(|(answer, _)| answer) {
            Ok(RouteAnswer { error: None, saved, restarts, .. }) => RoutingReply { ok: true, error: None, saved: Some(saved), partly: None, restarts: restarts.then_some(true) },
            Ok(RouteAnswer { error: Some(e), partly, .. }) => RoutingReply { ok: false, error: Some(e), saved: None, partly: Some(partly), restarts: None },
            Err(e) => failed(e),
        }
    }

    /// GET /api/setup: the DeckLink setup as it is; Setup is open (the setup ends when no surface shows it).
    pub(crate) fn look_at_setup(&self) -> WizardState {
        self.show.send(Command::Outputs(OutputCommand::Setup { id: RequestId::fresh(), request: WizardRequest::Look }));
        ui_state::wizard(&self.show.snapshot(), None)
    }

    /// POST /api/setup: started, answered or cancelled; the setup as the snapshot with the answer shows it.
    pub(crate) fn setup(&self, request: Result<WizardRequest, String>) -> WizardState {
        let answered = request.and_then(|request| ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Setup { id, request }), |s| s.answers.setup.as_ref()));
        match answered {
            Ok((answer, snapshot)) => ui_state::wizard(&snapshot, answer.err()),
            Err(e) => ui_state::wizard(&Snapshot::default(), Some(e)),
        }
    }
}
