//! Outputs opened, closed and opened again: a new routing, a failed output's retry, a card back.

use laterna_core::ports::{Output, OutputError};
use laterna_core::show::route::{describe, Route, Sink};

use crate::me::me::Me;
use super::me_outputs::is_card;
use super::reopen::Cards;
use super::routing::RoutePhase;

impl Me {
    /// One step of a new routing (apply_routes). An output stays open when its route's sink is still this ME's;
    /// only its feed and FTB change then. DeckLink outputs open together (one playback group), so when this
    /// ME's set of DeckLink outputs changes, all of them reopen.
    pub(in crate::me) fn reroute(&mut self, all: &[Route], phase: RoutePhase) -> Result<(), String> {
        let mine: Vec<&Route> = all.iter().filter(|r| r.me == self.name).collect();
        let decklinks = |rs: &mut dyn Iterator<Item = &Route>| -> Vec<String> {
            let mut v: Vec<String> = rs.filter_map(|r| if let Sink::DeckLink(d) = &r.sink { Some(d.clone()) } else { None }).collect();
            v.sort();
            v
        };
        let o = &mut self.outputs;
        // a failed output counts as one it has: a routing that changes something else (a trim, sent while dragging)
        // must not reopen the cards on air
        let dl_changed = decklinks(&mut mine.iter().copied()) != decklinks(&mut o.list.iter().map(|(r, _)| r).chain(o.down.iter().map(|(r, _)| r)));
        let stays = |r: &Route| mine.iter().any(|m| m.sink == r.sink) && !(dl_changed && is_card(r));
        match phase {
            RoutePhase::Retry => {
                o.reopen.now();
                Ok(())
            }
            RoutePhase::Close => {
                if dl_changed {
                    // a card being opened for the old routing: let go of it first
                    o.reopen.settle();
                }
                let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut o.list).into_iter().partition(|(r, _)| stays(r));
                o.list = keep;
                o.down.retain(|(r, _)| stays(r));
                for (r, mut out) in gone {
                    out.close(&self.gl);
                    drop(out);
                    log::info!("{}: output closed: {}", self.name, describe(&r));
                }
                Ok(())
            }
            RoutePhase::Open => {
                // the kept ones: their feed now
                for r in o.list.iter_mut().map(|(r, _)| r).chain(o.down.iter_mut().map(|(r, _)| r)) {
                    if let Some(m) = mine.iter().find(|m| m.sink == r.sink) {
                        *r = (*m).clone();
                    }
                }
                let new: Vec<Route> = mine.iter().filter(|m| m.sink != Sink::Window && !o.list.iter().any(|(r, _)| r.sink == m.sink) && !o.down.iter().any(|(r, _)| r.sink == m.sink)).map(|m| (*m).clone()).collect();
                // the DeckLink ones together, each other one alone: one that does not open keeps no other from opening
                let (cards, others): (Vec<Route>, Vec<Route>) = new.into_iter().partition(is_card);
                let mut errors = vec![];
                for new in std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|n| !n.is_empty()) {
                    match self.outputs.make.open(&new) {
                        Ok(opened) => {
                            for (r, out) in new.into_iter().zip(opened) {
                                if let Err(e) = self.add_output(r.clone(), out) {
                                    errors.push(format!("{}: {}", describe(&r), e));
                                    self.outputs.down.push((r, e));
                                }
                            }
                        }
                        Err(e) => {
                            self.outputs.down.extend(new.into_iter().map(|r| (r, e.clone())));
                            errors.push(e.to_string());
                        }
                    }
                }
                let res = if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) };
                self.feeds.route_window(&mine.iter().map(|r| (*r).clone()).collect::<Vec<_>>());
                self.follow_outputs();
                // feeds nobody takes any more
                let window = self.outputs.window.is_some();
                self.feeds.drop_unused(&self.gl.gl, self.outputs.routes(), window);
                if let Err(e) = &res {
                    log::warn!("{}: routing: {}", self.name, e);
                }
                res
            }
        }
    }

    /// An output that was opened goes on air (if it has the ME's frame size).
    pub(super) fn add_output(&mut self, r: Route, mut o: Box<dyn Output>) -> Result<(), OutputError> {
        if let Some((w, h)) = o.size().filter(|s| *s != (self.width, self.height)) {
            o.close(&self.gl);
            return Err(OutputError::GiveUp(format!("{}x{}, but ME {} is {}x{}", w, h, self.name, self.width, self.height)));
        }
        log::info!("{}: output: {} ← {} {}{}", self.name, describe(&r), self.name, r.feed.name(), if r.ftb { "" } else { " (no FTB)" });
        self.outputs.list.push((r, o));
        Ok(())
    }

    /// The ME's frame rate and pace from the outputs it has now (a failed card: its frame rate stays).
    pub(super) fn follow_outputs(&mut self) {
        let kept_card = self.outputs.down.iter().any(|(r, _)| is_card(r));
        self.pacing.follow(self.outputs.frame_rate(), kept_card);
    }

    /// Tries the failed outputs again every few seconds. DeckLink cards open on a thread. An ME's cards start
    /// together (fill and key on the same frame), so when one comes back the others restart with it; they stay on
    /// air until it is known that the failed one opens.
    pub(in crate::me) fn retry_step(&mut self) {
        if let Some(a) = self.outputs.reopen.finished() {
            match a.opened {
                Ok(mut cards) if a.probe => {
                    let (others, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.outputs.list).into_iter().partition(|(r, _)| is_card(r));
                    self.outputs.list = keep;
                    for (r, mut o) in others {
                        o.close(&self.gl);
                        cards.0.push(o);
                        log::info!("{}: {} restarts together with the output that comes back", self.name, describe(&r));
                        self.outputs.down.push((r, OutputError::Retry("restarts together with the ME's other DeckLink outputs".into())));
                    }
                    self.follow_outputs();
                    let all = self.outputs.down.iter().map(|(r, _)| r).filter(|r| is_card(r)).cloned().collect();
                    self.outputs.reopen.start(self.outputs.make.clone(), all, false, cards);
                }
                Ok(cards) => self.back(a.routes, cards.0),
                Err(e) => self.still_down(&a.routes, e),
            }
        }
        if !self.outputs.down.iter().any(|(_, e)| e.retried()) {
            return self.outputs.reopen.idle();
        }
        self.outputs.reopen.down();
        if !self.outputs.reopen.due() {
            return;
        }
        let (cards, others): (Vec<Route>, Vec<Route>) = self.outputs.down.iter().filter(|(_, e)| e.retried()).map(|(r, _)| r.clone()).partition(is_card);
        for r in others {
            let r = vec![r];
            match self.outputs.make.open(&r) {
                Ok(o) => self.back(r, o),
                Err(e) => self.still_down(&r, e),
            }
        }
        self.outputs.reopen.again();
        if !cards.is_empty() {
            let probe = self.outputs.list.iter().any(|(r, _)| is_card(r));
            self.outputs.reopen.start(self.outputs.make.clone(), cards, probe, Cards(vec![]));
        }
    }

    /// Failed outputs that were opened again.
    pub(super) fn back(&mut self, routes: Vec<Route>, opened: Vec<Box<dyn Output>>) {
        for (r, o) in routes.into_iter().zip(opened) {
            // the route as it is now (its feed or trim may have changed meanwhile)
            let Some(i) = self.outputs.down.iter().position(|(d, _)| d.sink == r.sink) else { continue };
            let (r, _) = self.outputs.down.remove(i);
            match self.add_output(r.clone(), o) {
                Ok(()) => self.outputs.reopen.opened(),
                Err(e) => self.outputs.down.push((r, e)),
            }
        }
        self.follow_outputs();
        self.outputs.reopen.again();
    }

    pub(super) fn still_down(&mut self, routes: &[Route], e: OutputError) {
        let mut said = vec![];
        for (r, why) in self.outputs.down.iter_mut().filter(|(d, _)| routes.iter().any(|r| r.sink == d.sink)) {
            if *why != e {
                said.push(format!("still down: {}: {}", describe(r), e));
                *why = e.clone();
            }
        }
        for s in said {
            log::warn!("{}: {}", self.name, s);
        }
        self.outputs.reopen.again();
    }

}
