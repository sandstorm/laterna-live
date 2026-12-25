//! `Web`: what every request works with (the show's handle, the images, the page), and what the UI asks of the
//! show: the state as JSON, commands sent, a routing or a step of the DeckLink setup asked and its answer awaited.

use std::sync::Arc;

use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{Command, NewTimeline, OutputCommand, RouteAnswer, RouteRequest, ShowCommand, WizardRequest};
use laterna_core::api::handle::SwitcherHandle;
use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::config::NewGroup;
use laterna_core::show::settings::{ShowMode, NOT_IN_SETUP_MODE};
use laterna_core::show::state::SettingsCommand;
use parking_lot::Mutex;

use crate::address::from_outside;
use crate::ask;
use crate::images::ImageLibrary;
use crate::messages::{RenderRequest, Reply, ServerMessage};
use crate::pairing::qr_code;
use crate::ui_files::me_changed;
use crate::ui_state::{self, ShowSetup, StateJson, WizardState};
use crate::Config;

/// What every request works with.
pub(crate) struct Web {
    pub(crate) config: Config,
    /// the port it listens on
    pub(crate) port: u16,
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
        let extra = ui_state::Extra { editor: self.config.editor.is_some(), images: &self.images, build: &self.build, start_note: self.config.folder.note() };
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
    pub(crate) fn set_outputs(&self, request: Result<RouteRequest, String>) -> RouteAnswer {
        let refused = |error| RouteAnswer::Refused { error };
        let request = match request {
            Ok(request) => request,
            Err(e) => return refused(e),
        };
        let other_mes = matches!(&request, RouteRequest::Apply(asked) | RouteRequest::ApplyWithRestart(asked) if asked.mes.is_some());
        let answer = ask::ask(&self.show, |id| Command::Outputs(OutputCommand::Route { id, request }), |s| s.answers.route.as_ref()).map_or_else(refused, |(answer, _)| answer);
        // (in part: the ME runs, an output of the new routing does not open)
        if other_mes && matches!(answer, RouteAnswer::Applied { .. } | RouteAnswer::Partly { .. }) {
            me_changed();
        }
        answer
    }

    /// GET /api/show: the show's files and folders, the other shows, and how a tablet gets here.
    pub(crate) fn show_setup(&self) -> ShowSetup {
        let addresses = from_outside(&self.config.addr, self.port, &self.config.pin);
        let code = addresses.first().and_then(|address| qr_code(address));
        ui_state::show_setup(&self.show.snapshot(), &self.config.root, &*self.config.folder, addresses, code)
    }

    /// POST /api/show/groups: one more folder of scenes.
    pub(crate) fn add_group(&self, group: Result<NewGroup, String>) -> Reply {
        let ask_added = |group| ask::ask(&self.show, |id| Command::Show(ShowCommand::AddGroup { id, group }), |s| s.answers.group.as_ref());
        Reply::of(group.and_then(ask_added).and_then(|(answer, _)| answer))
    }

    /// POST /api/timelines: an empty timeline, in setup mode or not.
    pub(crate) fn new_timeline(&self, timeline: Result<NewTimeline, String>) -> Reply {
        let ask_made = |timeline| ask::ask(&self.show, |id| Command::Show(ShowCommand::NewTimeline { id, timeline }), |s| s.answers.timeline.as_ref());
        Reply::of(timeline.and_then(ask_made).and_then(|(answer, _)| answer))
    }

    /// POST /api/renders: a render started, in setup mode only.
    pub(crate) fn start_render(&self, job: RenderRequest) -> Result<(), String> {
        let renders = self.config.renders.as_ref().ok_or("no renders here")?;
        if self.show.snapshot().mode != ShowMode::Setup {
            return Err(NOT_IN_SETUP_MODE.into());
        }
        match job {
            RenderRequest::Thumbnails => renders.new_thumbnails(),
            RenderRequest::AudioGains { song } => renders.measure_audio(&song),
        }
    }

    /// POST /api/renders/stop: the render that runs ends.
    pub(crate) fn stop_render(&self) -> Result<(), String> {
        self.config.renders.as_ref().ok_or("no renders here")?.stop();
        Ok(())
    }

    /// POST /api/song-folders: the timelines and the music player may use the sound files in `folder`, a path as a person types it.
    /// Not only in setup mode: songs are content, set up on the fly (`Command::needs_setup`).
    pub(crate) fn link_song_folder(&self, folder: &str) -> Result<(), String> {
        let found = self.config.folder.find_song_folder(folder).ok_or("there is no folder with sound files")?;
        self.show.snapshot().state.song_folders().with(found.clone())?;
        self.show.send(Command::Show(ShowCommand::Settings(SettingsCommand::LinkSongFolder { folder: found })));
        Ok(())
    }

    /// GET /api/setup: the DeckLink setup as it is; Setup is open (the setup ends when no controller shows it).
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
