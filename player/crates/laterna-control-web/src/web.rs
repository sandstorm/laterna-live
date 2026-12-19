//! `Web`: what every request works with (the show's handle, the images, Operate's page), and what the UI asks of the
//! show: the state as JSON, a message sent, a routing or a step of the DeckLink setup asked and its answer awaited.

use std::sync::Arc;

use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{Command, OutputCommand, RouteAnswer, WizardRequest};
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::Snapshot;
use parking_lot::Mutex;

use crate::ask;
use crate::images::ImageLibrary;
use crate::messages::{Message, OutputsRequest, Reply, RoutingReply};
use crate::ui_state::{self, WizardState};
use crate::Config;

/// What every request works with.
pub(crate) struct Web {
    pub(crate) config: Config,
    pub(crate) show: SwitcherHandle,
    pub(crate) images: ImageLibrary,
    /// Operate with its socket's port and the PIN in it
    pub(crate) operate: String,
    pub(crate) build: String,
    /// the state's JSON as last built, and the snapshot it is of: every open UI gets the same one
    pub(crate) built: Mutex<Option<(Arc<Snapshot>, Arc<str>)>>,
}

impl Web {
    /// The state as JSON text, built once per snapshot however many UIs are open.
    pub(crate) fn state_text(&self) -> Arc<str> {
        let snapshot = self.show.snapshot();
        // held during the build: another UI waits for this one instead of building its own
        let mut built = self.built.lock();
        if let Some((_, text)) = built.as_ref().filter(|(built_of, _)| Arc::ptr_eq(built_of, &snapshot)) {
            return text.clone();
        }
        let extra = ui_state::Extra { editor: self.config.editor.is_some(), images: &self.images, build: &self.build };
        let text: Arc<str> = serde_json::to_string(&ui_state::state(&snapshot, &extra)).unwrap_or_default().into();
        *built = Some((snapshot, text.clone()));
        text
    }

    /// A message from Operate: sent; what it says back matters only for an error.
    pub(crate) fn operate(&self, message: Result<Message, String>) -> Reply {
        let command = message.and_then(|message| message.command(&self.show.snapshot()));
        Reply::of(command.map(|command| self.show.send(command)))
    }

    /// POST /api/outputs.
    pub(crate) fn set_outputs(&self, request: Result<OutputsRequest, String>) -> RoutingReply {
        let failed = |e| RoutingReply { ok: false, error: Some(e), saved: None, partly: None };
        let routing = match request {
            Err(e) => return failed(e),
            Ok(OutputsRequest::Retry { retry: true }) => {
                let retried = ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Retry(id)), |s| s.answers.retry.as_ref()).and_then(|(answer, _)| answer);
                return match retried {
                    Ok(()) => RoutingReply { ok: true, error: None, saved: None, partly: None },
                    Err(e) => failed(e),
                };
            }
            Ok(OutputsRequest::Retry { retry: false }) => return failed("{\"routes\": [...]} needed".into()),
            Ok(OutputsRequest::Routing(routing)) => routing,
        };
        let request = match routing.request() {
            Ok(request) => request,
            Err(e) => return failed(e),
        };
        match ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Route(id, request)), |s| s.answers.route.as_ref()).map(|(answer, _)| answer) {
            Ok(RouteAnswer { error: None, saved, .. }) => RoutingReply { ok: true, error: None, saved: Some(saved), partly: None },
            Ok(RouteAnswer { error: Some(e), partly, .. }) => RoutingReply { ok: false, error: Some(e), saved: None, partly: Some(partly) },
            Err(e) => failed(e),
        }
    }

    /// GET /api/setup: the DeckLink setup as it is; Setup is open (the setup ends when no surface shows it).
    pub(crate) fn look_at_setup(&self) -> WizardState {
        self.show.send(Command::Outputs(OutputCommand::Setup(RequestId::fresh(), WizardRequest::Look)));
        ui_state::wizard(&self.show.snapshot(), None)
    }

    /// POST /api/setup: started, answered or cancelled; the setup as the snapshot with the answer shows it.
    pub(crate) fn setup(&self, request: Result<WizardRequest, String>) -> WizardState {
        let answered = request.and_then(|request| ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Setup(id, request)), |s| s.answers.setup.as_ref()));
        match answered {
            Ok((answer, snapshot)) => ui_state::wizard(&snapshot, answer.err()),
            Err(e) => ui_state::wizard(&Snapshot::default(), Some(e)),
        }
    }
}
