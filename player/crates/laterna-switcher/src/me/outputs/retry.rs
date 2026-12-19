//! Failed outputs opened again by themselves, every few seconds: the others here, DeckLink cards on `Reopen`'s
//! thread.

use laterna_core::ports::{Output, OutputError};
use laterna_core::show::route::{describe, Route};

use crate::me::me::Me;
use super::me_outputs::is_card;
use super::reopen::{Attempt, Cards};

impl Me {
    /// Takes the result of a finished attempt on the cards' thread, then starts the next tries that are due.
    pub(in crate::me) fn retry_step(&mut self) {
        if let Some(attempt) = self.outputs.reopen.finished() {
            self.take_attempt(attempt);
        }
        if !self.outputs.down.iter().any(|(_, e)| e.retried()) {
            return self.outputs.reopen.idle();
        }
        self.outputs.reopen.down();
        if self.outputs.reopen.due() {
            self.retry_down();
        }
    }

    /// An ME's cards start together (fill and key on the same frame), so when one comes back the others restart with
    /// it. They stay on air until a probe has shown that the failed one opens.
    fn take_attempt(&mut self, attempt: Attempt) {
        match attempt.opened {
            Ok(cards) if attempt.probe => self.restart_cards(cards),
            Ok(cards) => self.back(attempt.routes, cards.0),
            Err(e) => self.still_down(&attempt.routes, e),
        }
    }

    /// The failed card opens: the cards on air close (on the thread, with `opened`), then all open together.
    fn restart_cards(&mut self, mut opened: Cards) {
        let (on_air, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.outputs.list).into_iter().partition(|(r, _)| is_card(r));
        self.outputs.list = keep;
        for (route, mut output) in on_air {
            output.close(&self.gl);
            opened.0.push(output);
            log::info!("{}: {} restarts together with the output that comes back", self.name, describe(&route));
            self.outputs.down.push((route, OutputError::Retry("restarts together with the ME's other DeckLink outputs".into())));
        }
        self.follow_outputs();
        let cards = self.outputs.down.iter().map(|(r, _)| r).filter(|r| is_card(r)).cloned().collect();
        self.outputs.reopen.start(self.outputs.make.clone(), cards, false, opened);
    }

    /// Tries the failed outputs that are retried: each other one here, the cards together on the thread (only a
    /// probe while other cards are on air).
    fn retry_down(&mut self) {
        let retried = self.outputs.down.iter().filter(|(_, e)| e.retried()).map(|(r, _)| r.clone());
        let (cards, others): (Vec<Route>, Vec<Route>) = retried.partition(is_card);
        for route in others {
            let routes = vec![route];
            match self.outputs.make.open(&routes) {
                Ok(opened) => self.back(routes, opened),
                Err(e) => self.still_down(&routes, e),
            }
        }
        self.outputs.reopen.again();
        if !cards.is_empty() {
            let probe = self.outputs.list.iter().any(|(r, _)| is_card(r));
            self.outputs.reopen.start(self.outputs.make.clone(), cards, probe, Cards(vec![]));
        }
    }

    /// Failed outputs that were opened again.
    fn back(&mut self, routes: Vec<Route>, opened: Vec<Box<dyn Output>>) {
        for (route, output) in routes.into_iter().zip(opened) {
            // the route as it is now (its feed or trim may have changed meanwhile)
            let Some(i) = self.outputs.down.iter().position(|(d, _)| d.sink == route.sink) else { continue };
            let (route, _) = self.outputs.down.remove(i);
            match self.add_output(route.clone(), output) {
                Ok(()) => self.outputs.reopen.opened(),
                Err(e) => self.outputs.down.push((route, e)),
            }
        }
        self.follow_outputs();
        self.outputs.reopen.again();
    }

    /// Failed outputs that did not open; a new reason is logged.
    fn still_down(&mut self, routes: &[Route], error: OutputError) {
        let mut said = vec![];
        for (route, why) in self.outputs.down.iter_mut().filter(|(d, _)| routes.iter().any(|r| r.sink == d.sink)) {
            if *why != error {
                said.push(format!("still down: {}: {}", describe(route), error));
                *why = error.clone();
            }
        }
        for line in said {
            log::warn!("{}: {}", self.name, line);
        }
        self.outputs.reopen.again();
    }
}
