//! Commands for the outputs: routing, identify, retry, windows, the show's frame rate, the DeckLink setup. The
//! answers of those that wait for the MEs are kept by their threads (`record`) for the next snapshot.

use laterna_core::api::answer::RequestId;
use laterna_core::api::command::{IdentifyRequest, MeId, OutputCommand, RouteAnswer, RouteRequest, WindowCommand, WindowPlace, WizardRequest};
use laterna_core::ports::Windows;
use laterna_core::show::config::MeName;
use laterna_core::show::route::Sink;
use laterna_core::show::settings::AlwaysOnTop;

use crate::clock::FrameRate;
use crate::me::{self, Cmd};
use super::desk::{record, Desk};
use super::routing::{self, Routing, ShowWindows};
use super::setup;
use super::switcher::Shared;

/// What a routing or retry gets while the setup has the cards.
const SETUP_RUNS: &str = "the DeckLink setup is running";

impl Desk {
    pub(super) fn outputs_command(&mut self, command: OutputCommand) {
        let me_count = self.mes.len();
        match command {
            OutputCommand::Route { id, request } => self.route_request(id, request),
            OutputCommand::Identify { outputs } => self.identify(outputs),
            OutputCommand::Retry(id) => self.retry(id),
            OutputCommand::Fullscreen { me: MeId(i) } if i < me_count => self.ports.windows.window(i, WindowCommand::Fullscreen),
            OutputCommand::ShowWindow { me: MeId(i), open, display } if i < me_count => {
                let place = display.map(WindowPlace::Display);
                self.ports.windows.window(i, WindowCommand::Show { open, place });
            }
            OutputCommand::Fullscreen { .. } | OutputCommand::ShowWindow { .. } => {}
            OutputCommand::SetAlwaysOnTop { on } => self.set_always_on_top(on),
            OutputCommand::DisplayRate { me: MeId(i) } if i < me_count => self.ports.windows.display_rate(i, self.mes[i].frame_rate),
            OutputCommand::ShowRate { me: MeId(i) } if i < me_count => self.show_rate(i),
            OutputCommand::DisplayRate { .. } | OutputCommand::ShowRate { .. } => {}
            OutputCommand::Setup { id, request } => self.setup(id, request),
        }
    }

    /// A routing request: refused while the setup runs or when `routing::plan` finds it wrong, else carried out.
    fn route_request(&mut self, id: RequestId, req: RouteRequest) {
        let refused = |e: &str| RouteAnswer { error: Some(e.to_string()), ..Default::default() };
        if self.routing.setup.running() {
            return record(&self.answers, |a| a.with_route(id, refused(SETUP_RUNS)));
        }
        let names: Vec<MeName> = self.routing.mes.iter().map(|(name, _)| name.clone()).collect();
        match routing::plan(&req, &names, &self.windows(), self.operator.displays.len()) {
            Ok(plan) => self.route(id, req, plan),
            Err(e) => record(&self.answers, |a| a.with_route(id, refused(&e))),
        }
    }

    /// A routing request: the windows as planned at once (what the next snapshot shows), applied on a
    /// thread of its own (it waits for every ME), then the windows opened or closed and the frame rate set.
    pub(super) fn route(&mut self, id: RequestId, req: RouteRequest, plan: routing::Plan) {
        let before = self.windows();
        if let Some(windows) = &plan.windows {
            for (slot, window) in self.mes.iter_mut().zip(&windows.mes) {
                slot.window = *window;
            }
            *self.routing.multiview.lock() = windows.multiview;
        }
        let (routing, port, answers, shared) = (self.routing.clone(), self.ports.windows.clone(), self.answers.clone(), self.shared.clone());
        std::thread::spawn(move || {
            let mut answer = routing::put_routes(&routing, &plan.routes, &plan.configs);
            if answer.error.is_none() || answer.partly {
                if let Some(windows) = &plan.windows {
                    show_windows(&*port, windows, &before);
                }
                if let Some(fps) = req.frame_rate {
                    answer = set_frame_rate(&routing, &shared, fps).unwrap_or(answer);
                }
            }
            record(&answers, |a| a.with_route(id, answer));
        });
    }

    /// Every ME, and the multiview's window, shows the test image on the outputs asked for, their lines cut to 60
    /// characters.
    fn identify(&self, asks: Vec<IdentifyRequest>) {
        let line = |text: &String| text.chars().take(60).collect::<String>();
        let asks: Vec<IdentifyRequest> = asks.into_iter().map(|ask| IdentifyRequest { lines: ask.lines.each_ref().map(line), ..ask }).collect();
        for me in self.running_mes() {
            me.send(Cmd::Identify(asks.clone()));
        }
        self.ports.windows.identify_multiview(asks.into_iter().find(|ask| ask.route.sink == Sink::MultiviewWindow));
    }

    /// Every ME tries its failed outputs again, on a thread (it waits for every ME).
    fn retry(&self, id: RequestId) {
        let (routing, answers) = (self.routing.clone(), self.answers.clone());
        if routing.setup.running() {
            return record(&answers, |a| a.with_retry(id, Err(SETUP_RUNS.into())));
        }
        std::thread::spawn(move || {
            let result = me::retry_outputs(&routing.mes);
            record(&answers, |a| a.with_retry(id, result));
        });
    }

    fn windows(&self) -> ShowWindows {
        ShowWindows { mes: self.mes.iter().map(|slot| slot.window).collect(), multiview: *self.routing.multiview.lock() }
    }

    /// The window side says whether ME `i`'s output window is shown.
    pub(super) fn window_shown(&mut self, i: usize, open: bool) {
        if let Some(window) = self.mes.get_mut(i).map(|slot| &mut slot.window) {
            window.open = open;
            window.has |= open;
        }
    }

    fn set_always_on_top(&mut self, on_top: AlwaysOnTop) {
        self.operator.always_on_top = on_top;
        self.ports.windows.always_on_top(on_top);
        log::info!("{}", if on_top.0 { "multiview: always on top" } else { "multiview: normal window" });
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
    /// DeckLink card keeps the card's), and the displays their output windows are fullscreen on.
    pub(super) fn set_show_frame_rate(&mut self, fps: FrameRate) {
        self.clock.set_frame_rate(fps);
        log::info!("the show runs at {} fps", fps);
        for (i, slot) in self.mes.iter_mut().enumerate().filter(|(_, slot)| !slot.own_frame_rate) {
            slot.frame_rate = fps;
            if let Some(me) = &slot.me {
                me.send(Cmd::FrameRate(fps));
            }
            self.ports.windows.frame_rate(i, fps);
        }
    }

    /// The show runs at the refresh rate of ME `i`'s output display until it ends.
    pub(super) fn show_rate(&mut self, i: usize) {
        let Some(hz) = FrameRate::from_fps(self.ports.windows.refresh_hz(i)).filter(|r| r.fps() >= 1.0) else { return };
        if self.clock.internal() {
            return log::info!("the show has an internal clock: its frame rate is set in Setup");
        }
        self.clock.set_frame_rate(hz);
        // an ME with a DeckLink card keeps the card's rate
        for slot in &mut self.mes {
            slot.frame_rate = hz;
            if let Some(me) = &slot.me {
                me.send(Cmd::FrameRate(hz));
            }
        }
        log::info!("the show runs at {} fps until it ends", hz);
    }
}

/// Opens, closes or moves the windows whose state or display a routing changed.
fn show_windows(port: &dyn Windows, windows: &ShowWindows, before: &ShowWindows) {
    for (i, (window, was)) in windows.mes.iter().zip(&before.mes).enumerate() {
        if (window.open, window.display) != (was.open, was.display) {
            port.window(i, WindowCommand::Show { open: window.open, place: Some(WindowPlace::of(window.display)) });
        }
    }
    let (window, was) = (windows.multiview, before.multiview);
    if (window.open, window.display) != (was.open, was.display) {
        port.multiview(window.open, WindowPlace::of(window.display));
    }
}

/// A routing's frame rate: set (by the loop, in its next round), and saved; the answer when saving fails.
fn set_frame_rate(routing: &Routing, shared: &Shared, fps: FrameRate) -> Option<RouteAnswer> {
    *shared.show_frame_rate.lock() = Some(fps);
    let error = routing::save_frame_rate(routing, fps).err()?;
    Some(RouteAnswer { error: Some(error), partly: true, saved: false })
}
