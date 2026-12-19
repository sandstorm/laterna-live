//! Commands for the outputs: routing, identify, retry, windows, the show's frame rate, the DeckLink setup. The
//! answers of those that wait for the MEs are kept by their threads (`record`) for the next snapshot.

use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{Command, MeId, OutputCommand, RouteAnswer, RouteRequest, WindowCommand};

use crate::clock::{ClockThread, Rate};
use crate::me::{self, Cmd};
use super::desk::{record, Desk};
use super::{routing, setup};

/// What a routing or retry gets while the setup has the cards.
const SETUP_RUNS: &str = "the DeckLink setup is running";

impl Desk {
    pub(super) fn outputs_command(&mut self, c: OutputCommand) {
        let n = self.mes.len();
        let (o, answers) = (self.routing.clone(), self.answers.clone());
        match c {
            OutputCommand::Route(id, req) => {
                let refused = |e: &str| RouteAnswer { error: Some(e.to_string()), ..Default::default() };
                if o.setup.running() {
                    return record(&answers, |a| a.with_route(id, refused(SETUP_RUNS)));
                }
                let names: Vec<String> = o.mes.iter().map(|m| m.0.clone()).collect();
                match routing::plan(&req, &names, &self.windows, self.displays.len()) {
                    Ok(plan) => self.route(id, req, plan),
                    Err(e) => record(&answers, |a| a.with_route(id, refused(&e))),
                }
            }
            OutputCommand::Identify(asks) => {
                for h in &self.mes {
                    h.send(Cmd::Identify(asks.clone()));
                }
            }
            OutputCommand::Retry(id) => {
                if o.setup.running() {
                    return record(&answers, |a| a.with_retry(id, Err(SETUP_RUNS.into())));
                }
                // (waits for every ME)
                std::thread::spawn(move || {
                    let r = me::retry_outputs(&o.mes);
                    record(&answers, |a| a.with_retry(id, r));
                });
            }
            OutputCommand::ShowFps(fps) => self.set_show_fps(fps),
            OutputCommand::Window(MeId(i), w) if i < n => self.ports.windows.window(i, w),
            OutputCommand::Window(..) => {}
            OutputCommand::WindowShown(MeId(i), open) => {
                if let Some(w) = self.windows.get_mut(i) {
                    w.open = open;
                    w.has |= open;
                }
            }
            OutputCommand::Displays(d) => self.displays = d,
            OutputCommand::OnTop(on) => {
                self.on_top = on;
                self.ports.windows.on_top(on);
                log::info!("{}", if on { "multiview: always on top" } else { "multiview: normal window" });
            }
            OutputCommand::DisplayRate(MeId(i)) if i < n => self.ports.windows.display_rate(i, self.fps[i]),
            OutputCommand::ShowRate(MeId(i)) if i < n => self.show_rate(i),
            OutputCommand::DisplayRate(_) | OutputCommand::ShowRate(_) => {}
            OutputCommand::Setup(id, req) => {
                // (an answer to the wizard waits for its next question)
                std::thread::spawn(move || {
                    let r = setup::request(&o, req);
                    record(&answers, |a| a.with_setup(id, r));
                });
            }
        }
    }

    /// A routing request: the windows as planned at once (what the next snapshot shows), applied on a
    /// thread of its own (it waits for every ME), then the windows opened or closed and the frame rate set.
    pub(super) fn route(&mut self, id: RequestId, req: RouteRequest, plan: routing::Plan) {
        let before = self.windows.clone();
        if let Some(w) = &plan.windows {
            self.windows = w.clone();
        }
        let (o, show, answers) = (self.routing.clone(), self.owner.handle(), self.answers.clone());
        std::thread::spawn(move || {
            let mut answer = routing::put_routes(&o, &plan.routes, &plan.configs);
            if answer.error.is_none() || answer.partly {
                for (i, w) in plan.windows.iter().flatten().enumerate() {
                    if (w.open, w.display) != (before[i].open, before[i].display) {
                        show.send(Command::Outputs(OutputCommand::Window(MeId(i), WindowCommand::Show { open: w.open, display: w.display.filter(|_| w.has) })));
                    }
                }
                if let Some(fps) = req.fps {
                    show.send(Command::Outputs(OutputCommand::ShowFps(fps)));
                    if let Err(e) = routing::save_fps(&o, fps) {
                        answer = RouteAnswer { error: Some(e), partly: true, saved: false };
                    }
                }
            }
            record(&answers, |a| a.with_route(id, answer));
        });
    }

    /// The show runs at this rate from now on: its internal clock, the MEs without a rate of their own (one with a
    /// DeckLink card keeps the card's), and the displays their output windows are fullscreen on.
    pub(super) fn set_show_fps(&mut self, fps: Rate) {
        self.show_fps = fps;
        if self.clock_thread.take().is_some() {
            self.clock_thread = Some(ClockThread::start(&self.clock, fps));
        }
        log::info!("the show runs at {} fps", fps);
        for (i, h) in self.mes.iter().enumerate().filter(|(i, _)| !self.own_fps[*i]) {
            self.fps[i] = fps;
            h.send(Cmd::Fps(fps));
            self.ports.windows.fps(i, fps);
        }
    }

    /// The show runs at the refresh rate of ME `i`'s output display until it ends.
    pub(super) fn show_rate(&mut self, i: usize) {
        let Some(hz) = Rate::from_fps(self.ports.windows.refresh_hz(i)).filter(|r| r.fps() >= 1.0) else { return };
        if self.clock_thread.is_some() {
            return log::info!("the show has an internal clock: its frame rate is set in Setup");
        }
        self.show_fps = hz;
        // an ME with a DeckLink card keeps the card's rate
        for (k, h) in self.mes.iter().enumerate() {
            self.fps[k] = hz;
            h.send(Cmd::Fps(hz));
        }
        log::info!("the show runs at {} fps until it ends", hz);
    }
}
