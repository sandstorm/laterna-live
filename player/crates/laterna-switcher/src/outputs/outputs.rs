//! `Outputs`: what a thread sends out (its routed outputs, its windows, the down ones), and what it is told of them.

use std::sync::Arc;
use std::sync::mpsc::{channel, Receiver};

use laterna_base_gl::OffscreenGlContext;
use laterna_core::show::show_seconds::ShowSeconds;
use laterna_core::api::command::IdentifyRequest;
use laterna_core::api::me_view::RetryIn;
use laterna_core::ports::{Output, OutputError, OutputFactory};
use laterna_core::show::config::MeName;
use laterna_core::show::route::{describe, Route, Sink};

use crate::clock::FrameRate;
use crate::render::identify::Identify;
use super::presenter::{self, OutputsCmd};
use super::reopen::Reopen;
use super::routing::RoutePhase;
use super::flash::Flash;
use super::sections::Sections;
use super::presented_window::PresentedWindows;
use super::windows::Windows;

/// A DeckLink output: a thread's cards open and start together.
pub(super) fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

/// The groups outputs open in: the DeckLink ones together, each other one alone (one that does not open keeps no
/// other from opening).
pub(super) fn open_groups(routes: Vec<Route>) -> impl Iterator<Item = Vec<Route>> {
    let (cards, others): (Vec<Route>, Vec<Route>) = routes.into_iter().partition(is_card);
    std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|group| !group.is_empty())
}

/// Where a thread's outputs come from.
#[derive(Clone)]
pub struct OutputPorts {
    pub make: Arc<dyn OutputFactory>,
    /// the show's windows that are open now
    pub presented_windows: Arc<PresentedWindows>,
}

/// The outputs of a thread, on that thread.
pub struct Outputs {
    /// whose pictures they show (None: the multiview)
    pub(super) me: Option<MeName>,
    commands: Receiver<OutputsCmd>,
    /// the outputs (not the windows) with their routes
    pub(super) list: Vec<(Route, Box<dyn Output>)>,
    pub(super) windows: Windows,
    pub(super) make: Arc<dyn OutputFactory>,
    /// outputs that failed (while running or to open) and why; still routed here. A routing that keeps them does not
    /// reopen them, `retry_step` does (unless their error gives up)
    pub(super) down: Vec<(Route, OutputError)>,
    pub(super) reopen: Reopen,
    /// the outputs that show the test image
    pub(super) identify: Identify,
    /// what the outputs show that have a section
    pub(super) sections: Sections,
    /// the delay test's white frames
    pub(super) flash: Flash,
}

impl Outputs {
    /// Opens the outputs of `routes`: the DeckLink ones together, each other one alone. One that does
    /// not open (a card another program uses, not plugged in) is down, as if it had failed on air: the show starts
    /// without it, `retry_step` tries it again. The windows come once they are in `OutputPorts::presented_windows`.
    pub fn open(me: Option<MeName>, routes: &[Route], ports: OutputPorts, commands: Receiver<OutputsCmd>) -> Outputs {
        let sinks: Vec<Route> = routes.iter().filter(|r| r.sink.window().is_none() && r.open).cloned().collect();
        let (mut list, mut down): (Vec<(Route, Box<dyn Output>)>, Vec<(Route, OutputError)>) = (vec![], vec![]);
        for group in open_groups(sinks) {
            match ports.make.open(&group) {
                Ok(opened) => list.extend(group.into_iter().zip(opened)),
                Err(e) => down.extend(group.into_iter().map(|r| (r, e.clone()))),
            }
        }
        for (route, e) in &down {
            let retry = if e.retried() { "; tried again every few seconds" } else { "" };
            log::warn!("{}: OUTPUT DOWN: {}: {} (the show starts without it{})", presenter::name(me.as_ref()), describe(route), e, retry);
        }
        let windows = Windows::new(ports.presented_windows, routes);
        Outputs { me, commands, list, windows, make: ports.make, down, reopen: Reopen::default(), identify: Default::default(), sections: Default::default(), flash: Flash::default() }
    }

    /// Whose they are, for the log.
    pub(super) fn name(&self) -> &str {
        presenter::name(self.me.as_ref())
    }

    /// What the switcher asked since the last frame; true: there is a new routing. `size`: the pictures', `rate`: the
    /// frame rate, for the test image.
    pub fn follow_commands(&mut self, gl: &OffscreenGlContext, size: (i32, i32), rate: FrameRate) -> bool {
        let mut routed = false;
        while let Ok(command) = self.commands.try_recv() {
            match command {
                OutputsCmd::Route(routes, phase, ack) => {
                    routed |= phase == RoutePhase::Open;
                    let _ = ack.send(self.reroute(gl, &routes, phase));
                }
                OutputsCmd::Windows(ack) => {
                    self.windows.look_up(gl);
                    if let Some(ack) = ack {
                        let _ = ack.send(());
                    }
                }
                OutputsCmd::Identify(asked) => self.show_test_images(gl, asked, size, rate),
                OutputsCmd::Flash(sink, times) => self.flash(gl, sink, times, size),
            }
        }
        routed
    }

    fn show_test_images(&mut self, gl: &OffscreenGlContext, asked: Vec<IdentifyRequest>, size: (i32, i32), rate: FrameRate) {
        let mine = asked.into_iter().filter(|ask| ask.route.me() == self.me.as_ref()).collect();
        if let Err(e) = self.identify.set(&gl.gl, mine, size, rate) {
            log::warn!("{}: test image: {}", self.name(), e);
        }
    }

    fn flash(&mut self, gl: &OffscreenGlContext, sink: Sink, times: Vec<ShowSeconds>, size: (i32, i32)) {
        let routed = self.routes().any(|route| route.sink.is(&sink));
        if !routed {
            return;
        }
        if let Err(e) = self.flash.add(&gl.gl, sink, times, size) {
            log::warn!("{}: delay test: {}", self.name(), e);
        }
    }

    /// The frame sizes the outputs need (a DeckLink mode).
    pub fn sizes(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.list.iter().filter_map(|(_, output)| output.size())
    }

    /// The open outputs and windows, each with its size (Syphon has none: it takes what it gets).
    pub(super) fn destinations(&self) -> impl Iterator<Item = (&Route, Option<(i32, i32)>)> {
        let windows = self.windows.shown().map(|(route, window)| (route, Some(window.size())));
        self.list.iter().map(|(route, output)| (route, output.size())).chain(windows)
    }

    /// The sizes of those that have one.
    pub fn shown_sizes(&self) -> Vec<(Route, (i32, i32))> {
        self.destinations().filter_map(|(route, size)| Some((route.clone(), size?))).collect()
    }

    /// The frame rate of an output with its own clock (DeckLink), if one is open.
    pub fn frame_rate(&self) -> Option<FrameRate> {
        self.list.iter().find_map(|(_, output)| output.frame_rate())
    }

    /// A card failed and is still routed here.
    pub fn misses_a_card(&self) -> bool {
        self.down.iter().any(|(route, _)| is_card(route))
    }

    /// The routes that take a picture now: of the open outputs and the open windows.
    pub fn routes(&self) -> impl Iterator<Item = &Route> {
        self.list.iter().map(|(route, _)| route).chain(self.windows.shown().map(|(route, _)| route))
    }

    pub fn windows(&self) -> &Windows {
        &self.windows
    }

    /// The failed outputs and windows, and why.
    pub fn down(&self) -> Vec<(Route, String)> {
        self.down.iter().map(|(route, e)| (route.clone(), e.to_string())).chain(self.windows.down()).collect()
    }

    /// When the failed outputs are tried again.
    pub fn retry_in(&self) -> RetryIn {
        self.reopen.retry_in()
    }

    /// What is wrong with the outputs (`MeView::warnings`).
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings: Vec<String> = self.down.iter().map(|(route, e)| format!("OUTPUT DOWN: {}: {}", describe(route), e)).collect();
        warnings.extend(self.windows.down().map(|(route, e)| format!("OUTPUT DOWN: {}: {} (tried again every second)", describe(&route), e)));
        warnings.extend(self.windows.shown().filter_map(|(route, window)| Some(format!("{}: {}", describe(route), window.advice()?))));
        warnings
    }

    /// The thread presents nothing any more: its windows are let go, and what it is asked is refused at once.
    pub fn stop(&mut self, gl: &OffscreenGlContext) {
        self.windows.let_go(gl);
        self.commands = channel().1;
    }

    /// The end, while the context is current.
    pub fn close(&mut self, gl: &OffscreenGlContext) {
        self.stop(gl);
        for (_, output) in self.list.iter_mut() {
            output.close(gl);
        }
        self.reopen.settle();
        laterna_core::ports::join_retired();
        self.identify.clear(&gl.gl);
        self.flash.clear(&gl.gl);
        self.sections.delete(&gl.gl);
    }
}
