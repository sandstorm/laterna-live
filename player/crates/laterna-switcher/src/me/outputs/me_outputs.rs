//! `MeOutputs`: what an ME sends out (its routed outputs with their feeds, the output window, the down ones).

use std::sync::Arc;
use std::time::Instant;

use laterna_base_gl::OffscreenGlContext;
use laterna_core::ports::{Output, OutputError, OutputFactory};
use laterna_core::show::route::{describe, Route, Sink};

use crate::clock::FrameRate;
use crate::render::identify::Identify;
use super::out_surface::OutSurface;
use super::reopen::Reopen;

/// A DeckLink output: an ME's cards open and start together.
pub(super) fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

/// The groups outputs open in: the DeckLink ones together, each other one alone (one that does not open keeps no
/// other from opening).
pub(super) fn open_groups(routes: Vec<Route>) -> impl Iterator<Item = Vec<Route>> {
    let (cards, others): (Vec<Route>, Vec<Route>) = routes.into_iter().partition(is_card);
    std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|group| !group.is_empty())
}

/// The outputs of an ME.
pub struct MeOutputs {
    /// the outputs (not the window) with their routes
    pub(in crate::me) list: Vec<(Route, Box<dyn Output>)>,
    pub(in crate::me) make: Arc<dyn OutputFactory>,
    /// outputs that failed (while running or to open) and why; still routed here. A routing that keeps them does not
    /// reopen them, `retry_step` does (unless their error gives up)
    pub(in crate::me) down: Vec<(Route, OutputError)>,
    pub(in crate::me) reopen: Reopen,
    /// the outputs that show the test image
    pub(in crate::me) identify: Identify,
    /// the output window while it is shown
    pub(in crate::me) window: Option<Arc<OutSurface>>,
    /// the output window failed: why, and when it is tried again
    pub(in crate::me) window_down: Option<(String, Instant)>,
}

impl MeOutputs {
    /// Opens the outputs of `routes` (not the window): the DeckLink ones together, each other one alone. One that does
    /// not open (a card another program uses, not plugged in) is down, as if it had failed on air: the show starts
    /// without it, `retry_step` tries it again.
    pub fn open(me: &str, routes: &[Route], make: Arc<dyn OutputFactory>) -> MeOutputs {
        let sinks: Vec<Route> = routes.iter().filter(|r| r.sink != Sink::Window && r.open).cloned().collect();
        let (mut list, mut down): (Vec<(Route, Box<dyn Output>)>, Vec<(Route, OutputError)>) = (vec![], vec![]);
        for group in open_groups(sinks) {
            match make.open(&group) {
                Ok(opened) => list.extend(group.into_iter().zip(opened)),
                Err(e) => down.extend(group.into_iter().map(|r| (r, e.clone()))),
            }
        }
        for (route, e) in &down {
            let retry = if e.retried() { "; tried again every few seconds" } else { "" };
            log::warn!("{}: OUTPUT DOWN: {}: {} (the show starts without it{})", me, describe(route), e, retry);
        }
        MeOutputs { list, make, down, reopen: Reopen::default(), identify: Default::default(), window: None, window_down: None }
    }

    /// The frame sizes the outputs need (a DeckLink mode).
    pub fn sizes(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.list.iter().filter_map(|(_, output)| output.size())
    }

    /// The frame rate of an output with its own clock (DeckLink), if one is open.
    pub fn frame_rate(&self) -> Option<FrameRate> {
        self.list.iter().find_map(|(_, output)| output.frame_rate())
    }

    /// The routes of the open outputs.
    pub fn routes(&self) -> impl Iterator<Item = &Route> {
        self.list.iter().map(|(r, _)| r)
    }

    /// The output window from now on (none: closed); a new one has not failed.
    pub fn set_window(&mut self, window: Option<Arc<OutSurface>>) {
        self.window = window;
        self.window_down = None;
    }

    /// What is wrong with the outputs (`MeView::warnings`).
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings: Vec<String> = self.down.iter().map(|(r, e)| format!("OUTPUT DOWN: {}: {}", describe(r), e)).collect();
        warnings.extend(self.window_down.iter().map(|(e, _)| format!("OUTPUT DOWN: window: {} (tried again every second)", e)));
        warnings.extend(self.window.as_ref().and_then(|w| w.advice()).map(|a| format!("output display: {}", a)));
        warnings
    }

    /// The end, while the context is current.
    pub fn close(&mut self, gl: &OffscreenGlContext) {
        for (_, output) in self.list.iter_mut() {
            output.close(gl);
        }
        self.reopen.settle();
        laterna_core::ports::join_retired();
        self.identify.clear(&gl.gl);
    }
}
