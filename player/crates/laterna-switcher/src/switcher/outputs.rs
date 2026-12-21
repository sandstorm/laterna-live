//! Commands for the outputs: routing, identify, retry, the show's frame rate, the DeckLink setup. The
//! answers of those that wait for the presenting threads are kept by their own threads (`record`) for the next snapshot.

use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{IdentifyRequest, MeId, OutputCommand, RouteAnswer, RouteRequest, WizardRequest};
use laterna_core::show::restart::Drastic;
use laterna_core::show::route::Route;

use crate::clock::FrameRate;
use crate::me::Cmd;
use crate::multiview;
use crate::outputs::{self, OutputsCmd};
use super::config::Ending;
use super::desk::{record, Desk};
use super::routing;
use super::setup;

/// What a routing or retry gets while the setup has the cards.
pub(super) const SETUP_RUNS: &str = "the DeckLink setup is running";

impl Desk {
    pub(super) fn outputs_command(&mut self, command: OutputCommand) {
        match command {
            OutputCommand::Route { id, request } => self.route_request(id, request),
            OutputCommand::Identify { outputs } => self.identify(outputs),
            OutputCommand::Retry(id) => self.retry(id),
            OutputCommand::Fullscreen { me, on } => self.full_screen(me, on),
            OutputCommand::ShowWindow { me, open } => self.show_window(me, open),
            OutputCommand::DisplayRate { me } => {
                if let (Some(window), Some(slot)) = (self.window_of(me), self.mes.get(me.index())) {
                    self.ports.windows.display_rate(window.id, slot.frame_rate);
                }
            }
            OutputCommand::ShowRate { me } => self.show_rate(me),
            OutputCommand::Setup { id, request } => self.setup(id, request),
        }
    }

    /// A routing request: refused, carried out while the show runs, or saved for a new start of the show if it needs one
    /// and that is asked for.
    fn route_request(&mut self, id: RequestId, request: RouteRequest) {
        let refused = |e: String| RouteAnswer { error: Some(e), ..Default::default() };
        if self.routing.setup.running() {
            return record(&self.answers, |a| a.with_route(id, refused(SETUP_RUNS.into())));
        }
        let now = self.routing.routes.lock().clone();
        if request.trim {
            return self.apply_routes(Some(id), routing::with_trims(&now, &request.routes));
        }
        let drastic = match routing::check(&request, &self.routing.mes(), &now, self.clock.frame_rate(), self.operator.displays.len()) {
            Ok(drastic) => drastic,
            Err(e) => return record(&self.answers, |a| a.with_route(id, refused(e))),
        };
        match (drastic, &self.routing.config) {
            (Some(drastic), _) if !request.restart => {
                let e = format!("{} changes only when the show starts again", drastic.name());
                record(&self.answers, |a| a.with_route(id, refused(e)));
            }
            (Some(drastic), Some(_)) => self.start_again(id, &request, drastic),
            // without a show.json there is nothing to start again from: it is changed as well as that goes while it runs
            (Some(_), None) => {
                if let Some(rate) = request.frame_rate {
                    self.set_show_frame_rate(rate);
                }
                self.apply_routes(Some(id), request.routes);
            }
            (None, _) => self.apply_routes(Some(id), request.routes),
        }
    }

    /// The show starts again with this routing and frame rate, once they are saved.
    fn start_again(&self, id: RequestId, request: &RouteRequest, drastic: Drastic) {
        let saved = self.routing.config.as_ref().map_or(Ok(()), |config| config.save_for_restart(&request.routes, request.frame_rate));
        let answer = match saved {
            Ok(()) => {
                log::info!("{} changes: the show starts again", drastic.name());
                *self.shared.ending.lock() = Some(Ending::Restart);
                RouteAnswer { saved: true, restarts: true, ..Default::default() }
            }
            Err(e) => RouteAnswer { error: Some(e), ..Default::default() },
        };
        record(&self.answers, |a| a.with_route(id, answer));
    }

    /// These routes (checked) from now on: in the snapshot at once, applied on a thread of its own (it waits for every
    /// presenting thread). `id`: who waits for the answer.
    pub(super) fn apply_routes(&mut self, id: Option<RequestId>, routes: Vec<Route>) {
        *self.routing.routes.lock() = routes;
        let (routing, answers) = (self.routing.clone(), self.answers.clone());
        std::thread::spawn(move || {
            let answer = routing::apply(&routing);
            match id {
                Some(id) => record(&answers, |a| a.with_route(id, answer)),
                None => answer.error.iter().for_each(|e| log::warn!("routing: {}", e)),
            }
        });
    }

    /// Every presenting thread shows the test image on those of its outputs that are asked for, their lines cut to 60
    /// characters.
    fn identify(&self, asks: Vec<IdentifyRequest>) {
        let line = |text: &String| text.chars().take(60).collect::<String>();
        let asks: Vec<IdentifyRequest> = asks.into_iter().map(|ask| IdentifyRequest { lines: ask.lines.each_ref().map(line), ..ask }).collect();
        for presenter in &self.routing.presenters {
            let _ = presenter.commands.send(OutputsCmd::Identify(asks.clone()));
        }
    }

    /// Every failed output is tried again, on a thread (it waits for every presenting thread).
    fn retry(&self, id: RequestId) {
        let (routing, answers) = (self.routing.clone(), self.answers.clone());
        if routing.setup.running() {
            return record(&answers, |a| a.with_retry(id, Err(SETUP_RUNS.into())));
        }
        std::thread::spawn(move || {
            let result = outputs::retry_outputs(&routing.presenters);
            record(&answers, |a| a.with_retry(id, result));
        });
    }

    /// A step of the DeckLink setup, on a thread (an answer to the wizard waits for its next question).
    fn setup(&self, id: RequestId, req: WizardRequest) {
        let (routing, answers) = (self.routing.clone(), self.answers.clone());
        std::thread::spawn(move || {
            let result = setup::request(&routing, req);
            record(&answers, |a| a.with_setup(id, result));
        });
    }

    /// The show runs at this rate from now on: its internal clock, the MEs without a rate of their own (one with a
    /// DeckLink card keeps the card's), the multiview.
    fn set_show_frame_rate(&mut self, rate: FrameRate) {
        self.clock.set_frame_rate(rate);
        log::info!("the show runs at {} fps", rate);
        for slot in self.mes.iter_mut().filter(|slot| !slot.own_frame_rate) {
            slot.frame_rate = rate;
            if let Some(me) = &slot.me {
                me.send(Cmd::FrameRate(rate));
            }
        }
        if let Ok(multiview) = &self.multiview {
            multiview.send(multiview::Cmd::FrameRate(rate));
        }
    }

    /// The show runs at the refresh rate of the display ME `me`'s first window is on, until it ends.
    fn show_rate(&mut self, me: MeId) {
        let hz = self.window_of(me).map_or(0.0, |window| self.ports.windows.refresh_hz(window.id));
        let Some(rate) = FrameRate::from_fps(hz).filter(|rate| rate.fps() >= 1.0) else { return };
        if self.clock.internal() {
            return log::info!("the show has an internal clock: its frame rate is set in Setup");
        }
        self.set_show_frame_rate(rate);
        // (until it ends: those with a rate of their own too)
        for slot in self.mes.iter_mut().filter(|slot| slot.own_frame_rate) {
            slot.frame_rate = rate;
            if let Some(me) = &slot.me {
                me.send(Cmd::FrameRate(rate));
            }
        }
    }
}
