//! Commands for the outputs: routing (with the MEs and the frame rate it is for), identify, retry, the show's frame rate, the DeckLink setup. The
//! answers of those that wait for the presenting threads are kept by their own threads (`record`) for the next snapshot.

use laterna_show_types::time::ShowSeconds;
use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{IdentifyRequest, NewRouting, OutputCommand, RouteAnswer, RouteRequest, WizardRequest, DELAY_TEST_FLASHES};
use laterna_show_types::ids::MeId;
use laterna_core::ports::ConfigStore;
use laterna_core::show::routing::restart::{Drastic, Restart};
use laterna_core::show::routing::route::{describe, Route};

use crate::clock::{FrameRate, FrameTime};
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
            OutputCommand::DelayTest { output } => self.delay_test(output),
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

    /// A routing request: refused, carried out while the show runs, or saved for a new start of the show, or of one ME, if it
    /// needs one and that is asked for.
    fn route_request(&mut self, id: RequestId, request: RouteRequest) {
        if self.routing.setup.running() {
            return self.answer_route(id, RouteAnswer::Refused { error: SETUP_RUNS.into() });
        }
        let now = self.routing.routes.lock().clone();
        let (only_asked, may_restart) = (matches!(request, RouteRequest::Check(_)), matches!(request, RouteRequest::ApplyWithRestart(_)));
        let asked = match request {
            RouteRequest::Adjust { routes } => return self.apply_keeping_revision(Some(id), routing::adjusted(&now, &routes)),
            RouteRequest::Check(asked) | RouteRequest::Apply(asked) | RouteRequest::ApplyWithRestart(asked) => asked,
        };
        if asked.revision.is_some_and(|revision| revision != self.routing_revision) {
            return self.answer_route(id, RouteAnswer::Stale);
        }
        let mut asked = routing::resolved(asked, &self.routing.surfaces.lock());
        let mes = self.mes_now();
        asked.mes = asked.mes.filter(|asked| *asked != mes);
        let drastic = match routing::check(&asked, &self.routing.mes(), &now, self.clock.frame_rate(), self.reported.displays.len()) {
            Ok(drastic) => drastic,
            Err(error) => return self.answer_route(id, RouteAnswer::Refused { error }),
        };
        let Some(drastic) = drastic else {
            return if only_asked { self.answer_route(id, RouteAnswer::Live) } else { self.apply_routing(id, asked) };
        };
        let restart = Restart::of(drastic, &mes, asked.mes.as_deref());
        if !may_restart {
            return self.answer_route(id, RouteAnswer::NeedsRestart { restart });
        }
        match self.routing.config.clone() {
            Some(config) => match restart {
                Restart::Me(me) => self.restart_me(id, me, asked, &*config),
                Restart::Show => self.start_again(id, &asked, drastic, &*config),
            },
            None if asked.mes.is_some() => self.answer_route(id, RouteAnswer::Refused { error: "the show has no show.json: its MEs stay as they are".into() }),
            // without a show.json there is nothing to start again from: it is changed as well as that goes while it runs
            None => {
                if let Some(rate) = asked.frame_rate {
                    self.set_show_frame_rate(rate);
                }
                self.apply_routing(id, asked);
            }
        }
    }

    pub(super) fn answer_route(&self, id: RequestId, answer: RouteAnswer) {
        record(&self.answers, |answers| answers.with_route(id, answer));
    }

    /// The show starts again with this routing, frame rate and MEs, once they are saved.
    fn start_again(&self, id: RequestId, asked: &NewRouting, drastic: Drastic, config: &dyn ConfigStore) {
        let answer = match config.save_for_restart(&asked.routes, asked.surfaces.as_deref().unwrap_or_default(), asked.frame_rate, asked.mes.as_deref()) {
            Ok(renamed) => {
                self.state.rename_mes(&renamed);
                log::info!("{} changes: the show starts again", drastic.name());
                *self.shared.ending.lock() = Some(Ending::Restart);
                RouteAnswer::Restarting
            }
            Err(error) => RouteAnswer::Refused { error },
        };
        self.answer_route(id, answer);
    }

    /// ME `me` starts again with its new settings, then the new routing is applied to all; or all is as before.
    fn restart_me(&mut self, id: RequestId, me: MeId, asked: NewRouting, config: &dyn ConfigStore) {
        match self.change_me(me.index(), &asked, config) {
            Ok(()) => self.apply_routing(id, asked),
            Err(error) => self.answer_route(id, RouteAnswer::Refused { error }),
        }
    }

    /// The routes and surfaces of `asked` (checked) from now on.
    fn apply_routing(&mut self, id: RequestId, asked: NewRouting) {
        if let Some(surfaces) = asked.surfaces {
            *self.routing.surfaces.lock() = surfaces;
        }
        self.apply_routes(Some(id), asked.routes);
    }

    /// These routes (checked) from now on: in the snapshot at once, applied on a thread of its own (it waits for every
    /// presenting thread). `id`: who waits for the answer.
    pub(super) fn apply_routes(&mut self, id: Option<RequestId>, routes: Vec<Route>) {
        self.routing_revision = self.routing_revision.next();
        self.apply_keeping_revision(id, routes);
    }

    /// `apply_routes`, but as the same revision: only trims and sections changed.
    fn apply_keeping_revision(&mut self, id: Option<RequestId>, routes: Vec<Route>) {
        *self.routing.routes.lock() = routes;
        let (routing, answers, revision) = (self.routing.clone(), self.answers.clone(), self.routing_revision);
        std::thread::spawn(move || {
            let applied = routing::apply(&routing);
            let Some(id) = id else { return applied.err().iter().for_each(|e| log::warn!("routing: {}", e)) };
            let answer = match applied {
                Ok(saved) => RouteAnswer::Applied { saved, revision },
                Err(error) => RouteAnswer::Partly { error, revision },
            };
            record(&answers, |a| a.with_route(id, answer));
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

    /// The delay test's flashes on `output`, and a click on the PA for each, planned for the same frames of the show clock.
    fn delay_test(&self, output: Route) {
        let times = delay_test_frames(self.clock.clock().tick().at);
        log::info!("delay test: {} flashes on {}", times.len(), describe(&output));
        for presenter in &self.routing.presenters {
            let _ = presenter.commands.send(OutputsCmd::Flash(output.sink.clone(), times.clone()));
        }
        self.sound.clicks(&times);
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

/// The frames of a delay test that begins at `now`: the first a second later (the sound device has time to open, the click is planned
/// before it is heard, also with a delay below 0), then one every second, each a whole frame of the show clock.
fn delay_test_frames(now: FrameTime) -> Vec<ShowSeconds> {
    let second = (now.rate.fps().round() as i64).max(1);
    (1..=DELAY_TEST_FLASHES as i64).map(|n| ShowSeconds(now.plus(n * second).seconds())).collect()
}
