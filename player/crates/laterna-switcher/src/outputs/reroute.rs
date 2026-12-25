//! A new routing on one thread: the outputs it no longer has closed, the new ones opened.

use laterna_base_gl::OffscreenGlContext;
use laterna_core::ports::Output;
use laterna_core::show::routing::decklink_spec::DeckLinkSpec;
use laterna_core::show::routing::route::{describe, Route, Shown, Sink};

use super::outputs::{is_card, open_groups, Outputs};
use super::routing::RoutePhase;

impl Outputs {
    /// One step of a new routing (apply_routes). An output stays open when its route's sink is still this thread's;
    /// only what it shows changes then.
    pub(super) fn reroute(&mut self, gl: &OffscreenGlContext, all: &[Route], phase: RoutePhase) -> Result<(), String> {
        let mine: Vec<Route> = all.iter().filter(|route| route.me() == self.me.as_ref()).cloned().collect();
        match phase {
            RoutePhase::Retry => {
                self.reopen.now();
                Ok(())
            }
            RoutePhase::Close => {
                self.close_unrouted(gl, &mine);
                Ok(())
            }
            RoutePhase::Open => self.open_routed(gl, &mine),
        }
    }

    /// Closes the outputs `mine` no longer names. DeckLink outputs open together (one playback group), so when this
    /// thread's set of cards changes, all of them close here and open again in the next step.
    fn close_unrouted(&mut self, gl: &OffscreenGlContext, mine: &[Route]) {
        self.windows.close_unrouted(mine, gl);
        // a failed output counts as one it has: a routing that changes something else (a trim, sent while dragging)
        // must not reopen the cards on air
        let had = self.list.iter().map(|(r, _)| r).chain(self.down.iter().map(|(r, _)| r));
        let cards_changed = cards(mine.iter()) != cards(had);
        if cards_changed {
            // a card being opened for the old routing: let go of it first
            self.reopen.settle();
        }
        let stays = |r: &Route| mine.iter().any(|m| m.sink.is(&r.sink)) && !(cards_changed && is_card(r));
        let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.list).into_iter().partition(|(r, _)| stays(r));
        self.list = keep;
        self.down.retain(|(r, _)| stays(r));
        for (route, mut output) in gone {
            output.close(gl);
            drop(output);
            log::info!("{}: output closed: {}", self.name(), describe(&route));
        }
    }

    /// Gives the kept outputs their new routes and opens the ones `mine` adds; errors of single outputs, joined.
    fn open_routed(&mut self, gl: &OffscreenGlContext, mine: &[Route]) -> Result<(), String> {
        self.windows.open_routed(mine, gl);
        self.update_kept(mine);
        let errors = self.open_new(mine);
        if errors.is_empty() {
            return Ok(());
        }
        let errors = errors.join("; ");
        log::warn!("{}: routing: {}", self.name(), errors);
        Err(errors)
    }

    /// The outputs that stay (open or down) take their route as `mine` has it now: what they show, their trim.
    fn update_kept(&mut self, mine: &[Route]) {
        for route in self.list.iter_mut().map(|(r, _)| r).chain(self.down.iter_mut().map(|(r, _)| r)) {
            if let Some(new) = mine.iter().find(|m| m.sink.is(&route.sink)) {
                *route = new.clone();
            }
        }
    }

    /// Opens the outputs of `mine` this thread neither has nor lists as down; one that does not open is down.
    fn open_new(&mut self, mine: &[Route]) -> Vec<String> {
        let known = |sink: &Sink| self.list.iter().any(|(r, _)| r.sink.is(sink)) || self.down.iter().any(|(r, _)| r.sink.is(sink));
        let new: Vec<Route> = mine.iter().filter(|m| m.sink.window().is_none() && !known(&m.sink)).cloned().collect();
        let mut errors = vec![];
        for group in open_groups(new) {
            match self.make.open(&group) {
                Ok(opened) => group.into_iter().zip(opened).for_each(|(route, output)| self.add(route, output)),
                Err(e) => {
                    self.down.extend(group.into_iter().map(|r| (r, e.clone())));
                    errors.push(e.to_string());
                }
            }
        }
        errors
    }

    /// An output that was opened goes on air.
    pub(super) fn add(&mut self, route: Route, output: Box<dyn Output>) {
        let shows = match &route.shows {
            Shown::Me { me, feed, ftb } => format!("{} {}{}", me, feed.name(), if ftb.0 { "" } else { " (no FTB)" }),
            Shown::Multiview => "the multiview".to_string(),
        };
        log::info!("{}: output: {} ← {}", self.name(), describe(&route), shows);
        self.list.push((route, output));
    }
}

/// The DeckLink outputs of `routes`, sorted.
fn cards<'a>(routes: impl Iterator<Item = &'a Route>) -> Vec<DeckLinkSpec> {
    let mut cards: Vec<_> = routes.filter_map(|r| if let Sink::DeckLink(card) = &r.sink { Some(card.clone()) } else { None }).collect();
    cards.sort();
    cards
}
