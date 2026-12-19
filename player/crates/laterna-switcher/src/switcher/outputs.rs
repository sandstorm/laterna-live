//! Commands for the outputs: routing, identify, retry, windows, the show's frame rate, the DeckLink setup.

use laterna_core::api::command::{Command, MeId, OutputCommand, Reply, RouteAnswer, RouteRequest, WindowCommand};

use super::desk::Desk;
use super::routing::{self};
use super::setup::{self};
use crate::clock::{ClockThread, Rate};
use crate::me::{self, Cmd};

impl Desk {
    pub(super) fn outputs_command(&mut self, c: OutputCommand) {
        let n = self.mes.len();
        let o = self.routing.clone();
        match c {
            OutputCommand::Route(req, reply) => {
                let answer = |e: String| RouteAnswer { error: Some(e), ..Default::default() };
                if o.setup.running() {
                    return reply.send(answer("the DeckLink setup is running".into()));
                }
                let names: Vec<String> = o.mes.iter().map(|m| m.0.clone()).collect();
                match routing::plan(&req, &names, &self.windows, self.displays.len()) {
                    Ok(plan) => self.route(req, plan, reply),
                    Err(e) => reply.send(answer(e)),
                }
            }
            OutputCommand::Identify(asks) => {
                for h in &self.mes {
                    h.send(Cmd::Identify(asks.clone()));
                }
            }
            OutputCommand::Retry(reply) => {
                if o.setup.running() {
                    return reply.send(Err("the DeckLink setup is running".into()));
                }
                // (waits for every ME)
                std::thread::spawn(move || reply.send(me::retry_outputs(&o.mes)));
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
            OutputCommand::Setup(req, reply) => {
                // (an answer to the wizard waits for its next question)
                std::thread::spawn(move || reply.send(setup::request(&o, req)));
            }
        }
    }

    /// A routing request: the windows as planned at once (what the next snapshot shows), applied on a
    /// thread of its own (it waits for every ME), then the windows opened or closed and the frame rate set.
    pub(super) fn route(&mut self, req: RouteRequest, plan: routing::Plan, reply: Reply<RouteAnswer>) {
        let before = self.windows.clone();
        if let Some(w) = &plan.windows {
            self.windows = w.clone();
        }
        let (o, show) = (self.routing.clone(), self.owner.handle());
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
            reply.send(answer);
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
            return log::info!("the show has an internal clock: its frame rate is set on the Outputs page");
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
