//! A new routing on one ME: the outputs it no longer has closed, the new ones opened.

use laterna_core::ports::{Output, OutputError};
use laterna_core::show::route::{describe, Route, Sink};

use crate::me::me::Me;
use super::me_outputs::{is_card, open_groups};
use super::routing::RoutePhase;

impl Me {
    /// One step of a new routing (apply_routes). An output stays open when its route's sink is still this ME's;
    /// only its feed and FTB change then.
    pub(in crate::me) fn reroute(&mut self, all: &[Route], phase: RoutePhase) -> Result<(), String> {
        let mine: Vec<Route> = all.iter().filter(|r| r.me == self.name).cloned().collect();
        match phase {
            RoutePhase::Retry => {
                self.outputs.reopen.now();
                Ok(())
            }
            RoutePhase::Close => {
                self.close_unrouted(&mine);
                Ok(())
            }
            RoutePhase::Open => self.open_routed(&mine),
        }
    }

    /// Closes the outputs `mine` no longer names. DeckLink outputs open together (one playback group), so when this
    /// ME's set of cards changes, all of them close here and open again in the next step.
    fn close_unrouted(&mut self, mine: &[Route]) {
        let outputs = &mut self.outputs;
        // a failed output counts as one it has: a routing that changes something else (a trim, sent while dragging)
        // must not reopen the cards on air
        let had = outputs.list.iter().map(|(r, _)| r).chain(outputs.down.iter().map(|(r, _)| r));
        let cards_changed = card_names(mine.iter()) != card_names(had);
        if cards_changed {
            // a card being opened for the old routing: let go of it first
            outputs.reopen.settle();
        }
        let stays = |r: &Route| mine.iter().any(|m| m.sink == r.sink) && !(cards_changed && is_card(r));
        let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut outputs.list).into_iter().partition(|(r, _)| stays(r));
        outputs.list = keep;
        outputs.down.retain(|(r, _)| stays(r));
        for (route, mut output) in gone {
            output.close(&self.gl);
            drop(output);
            log::info!("{}: output closed: {}", self.name, describe(&route));
        }
    }

    /// Gives the kept outputs their new routes and opens the ones `mine` adds; errors of single outputs, joined.
    fn open_routed(&mut self, mine: &[Route]) -> Result<(), String> {
        self.update_kept(mine);
        let errors = self.open_new(mine);
        self.feeds.route_window(mine);
        self.follow_outputs();
        // feeds nobody takes any more
        let window = self.outputs.window.is_some();
        self.feeds.drop_unused(&self.gl.gl, self.outputs.routes(), window);
        if errors.is_empty() {
            return Ok(());
        }
        let errors = errors.join("; ");
        log::warn!("{}: routing: {}", self.name, errors);
        Err(errors)
    }

    /// The outputs that stay (open or down) take their route as `mine` has it now: its feed, FTB, trim.
    fn update_kept(&mut self, mine: &[Route]) {
        let outputs = &mut self.outputs;
        for route in outputs.list.iter_mut().map(|(r, _)| r).chain(outputs.down.iter_mut().map(|(r, _)| r)) {
            if let Some(new) = mine.iter().find(|m| m.sink == route.sink) {
                *route = new.clone();
            }
        }
    }

    /// Opens the outputs of `mine` this ME neither has nor lists as down; one that does not open is down.
    fn open_new(&mut self, mine: &[Route]) -> Vec<String> {
        let known = |sink: &Sink| self.outputs.list.iter().any(|(r, _)| &r.sink == sink) || self.outputs.down.iter().any(|(r, _)| &r.sink == sink);
        let new: Vec<Route> = mine.iter().filter(|m| m.sink != Sink::Window && !known(&m.sink)).cloned().collect();
        let mut errors = vec![];
        for group in open_groups(new) {
            match self.outputs.make.open(&group) {
                Ok(opened) => {
                    for (route, output) in group.into_iter().zip(opened) {
                        if let Err(e) = self.add_output(route.clone(), output) {
                            errors.push(format!("{}: {}", describe(&route), e));
                            self.outputs.down.push((route, e));
                        }
                    }
                }
                Err(e) => {
                    self.outputs.down.extend(group.into_iter().map(|r| (r, e.clone())));
                    errors.push(e.to_string());
                }
            }
        }
        errors
    }

    /// An output that was opened goes on air (if it has the ME's frame size).
    pub(super) fn add_output(&mut self, route: Route, mut output: Box<dyn Output>) -> Result<(), OutputError> {
        if let Some((w, h)) = output.size().filter(|s| *s != (self.width, self.height)) {
            output.close(&self.gl);
            return Err(OutputError::GiveUp(format!("{}x{}, but ME {} is {}x{}", w, h, self.name, self.width, self.height)));
        }
        let ftb = if route.ftb { "" } else { " (no FTB)" };
        log::info!("{}: output: {} ← {} {}{}", self.name, describe(&route), self.name, route.feed.name(), ftb);
        self.outputs.list.push((route, output));
        Ok(())
    }

    /// The ME's frame rate and pace from the outputs it has now (a failed card: its frame rate stays).
    pub(super) fn follow_outputs(&mut self) {
        let kept_card = self.outputs.down.iter().any(|(r, _)| is_card(r));
        self.pacing.follow(self.outputs.frame_rate(), kept_card);
    }
}

/// The DeckLink devices of `routes`, sorted.
fn card_names<'a>(routes: impl Iterator<Item = &'a Route>) -> Vec<String> {
    let mut names: Vec<String> = routes.filter_map(|r| if let Sink::DeckLink(d) = &r.sink { Some(d.clone()) } else { None }).collect();
    names.sort();
    names
}
