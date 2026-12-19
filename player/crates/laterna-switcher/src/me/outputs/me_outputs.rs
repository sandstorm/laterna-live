//! `MeOutputs`: what an ME sends out (its routed outputs with their feeds, the output window, the down ones).

use std::sync::Arc;
use std::time::Instant;

use laterna_base_gl::OffscreenGlContext;
use laterna_core::ports::{Output, OutputError, OutputFactory};
use laterna_core::show::route::{describe, Route, Sink};

use super::out_surface::OutSurface;
use super::reopen::Reopen;
use crate::clock::Rate;
use crate::render::identify::Identify;

/// A DeckLink output: an ME's cards open and start together.
pub(super) fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

/// The outputs of an ME.
pub struct MeOutputs {
    /// the outputs (not the window) with their routes
    pub(super) list: Vec<(Route, Box<dyn Output>)>,
    pub(super) make: Arc<dyn OutputFactory>,
    /// outputs that failed (while running or to open) and why; still routed here. A routing that keeps them does not
    /// reopen them, `retry_step` does (unless their error gives up)
    pub down: Vec<(Route, OutputError)>,
    pub reopen: Reopen,
    /// the outputs that show the test image
    pub identify: Identify,
    /// the output window while it is shown
    pub window: Option<Arc<OutSurface>>,
    /// the output window failed: why, and when it is tried again
    pub window_down: Option<(String, Instant)>,
}

impl MeOutputs {
    /// Opens the outputs of `routes` (not the window): the DeckLink ones together, each other one alone. One that does
    /// not open (a card another program uses, not plugged in) is down, as if it had failed on air: the show starts
    /// without it, `retry_step` tries it again.
    pub fn open(me: &str, routes: &[Route], make: Arc<dyn OutputFactory>) -> MeOutputs {
        let sinks: Vec<Route> = routes.iter().filter(|r| r.sink != Sink::Window && r.on).cloned().collect();
        let (cards, others): (Vec<Route>, Vec<Route>) = sinks.into_iter().partition(is_card);
        let (mut list, mut down): (Vec<(Route, Box<dyn Output>)>, Vec<(Route, OutputError)>) = (vec![], vec![]);
        for rs in std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|rs| !rs.is_empty()) {
            match make.open(&rs) {
                Ok(opened) => list.extend(rs.into_iter().zip(opened)),
                Err(e) => down.extend(rs.into_iter().map(|r| (r, e.clone()))),
            }
        }
        for (r, e) in &down {
            log::warn!("{}: OUTPUT DOWN: {}: {} ({})", me, describe(r), e, if e.retried() { "the show starts without it; tried again every few seconds" } else { "the show starts without it" });
        }
        MeOutputs { list, make, down, reopen: Reopen::default(), identify: Default::default(), window: None, window_down: None }
    }

    /// The frame sizes the outputs need (a DeckLink mode).
    pub fn sizes(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.list.iter().filter_map(|(_, o)| o.size())
    }

    /// The frame rate of an output with its own clock (DeckLink), if one is open.
    pub fn frame_rate(&self) -> Option<Rate> {
        self.list.iter().find_map(|(_, o)| o.frame_rate())
    }

    /// The routes of the open outputs.
    pub fn routes(&self) -> impl Iterator<Item = &Route> {
        self.list.iter().map(|(r, _)| r)
    }

    pub fn set_window(&mut self, w: Option<Arc<OutSurface>>) {
        self.window = w;
        self.window_down = None;
    }

    /// What is wrong with the outputs (`MeView::warnings`).
    pub fn warnings(&self) -> Vec<String> {
        let mut v: Vec<String> = self.down.iter().map(|(r, e)| format!("OUTPUT DOWN: {}: {}", describe(r), e)).collect();
        v.extend(self.window_down.iter().map(|(e, _)| format!("OUTPUT DOWN: window: {} (tried again every second)", e)));
        v.extend(self.window.as_ref().and_then(|w| w.advice()).map(|a| format!("output display: {}", a)));
        v
    }

    /// The end, while the context is current.
    pub fn close(&mut self, gl: &OffscreenGlContext) {
        for (_, o) in self.list.iter_mut() {
            o.close(gl);
        }
        self.reopen.settle();
        laterna_core::ports::join_retired();
        self.identify.clear(&gl.gl);
    }
}
