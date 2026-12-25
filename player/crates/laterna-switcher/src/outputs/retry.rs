//! Failed outputs opened again by themselves, every few seconds: the others here, DeckLink cards on `Reopen`'s
//! thread.

use laterna_base_gl::OffscreenGlContext;
use laterna_core::ports::{Output, OutputError};
use laterna_core::show::routing::route::{describe, Route};

use super::outputs::{is_card, Outputs};
use super::reopen::{Attempt, Cards};

impl Outputs {
    /// Takes the result of a finished attempt on the cards' thread, then starts the next tries that are due. True: the
    /// open outputs are others now.
    pub fn retry_step(&mut self, gl: &OffscreenGlContext) -> bool {
        let taken = self.reopen.finished().is_some_and(|attempt| self.take_attempt(gl, attempt));
        if !self.down.iter().any(|(_, e)| e.retried()) {
            self.reopen.idle();
            return taken;
        }
        self.reopen.down();
        let back = self.reopen.due() && self.retry_down();
        taken || back
    }

    /// A thread's cards start together (fill and key on the same frame), so when one comes back the others restart with
    /// it. They stay on air until a probe has shown that the failed one opens.
    fn take_attempt(&mut self, gl: &OffscreenGlContext, attempt: Attempt) -> bool {
        match attempt.opened {
            Ok(cards) if attempt.probe => self.restart_cards(gl, cards),
            Ok(cards) => self.back(attempt.routes, cards.0),
            Err(e) => {
                self.still_down(&attempt.routes, e);
                return false;
            }
        }
        true
    }

    /// The failed card opens: the cards on air close (on the thread, with `opened`), then all open together.
    fn restart_cards(&mut self, gl: &OffscreenGlContext, mut opened: Cards) {
        let (on_air, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.list).into_iter().partition(|(r, _)| is_card(r));
        self.list = keep;
        for (route, mut output) in on_air {
            output.close(gl);
            opened.0.push(output);
            log::info!("{}: {} restarts together with the output that comes back", self.name(), describe(&route));
            self.down.push((route, OutputError::Retry("restarts together with the other DeckLink outputs beside it".into())));
        }
        let cards = self.down.iter().map(|(r, _)| r).filter(|r| is_card(r)).cloned().collect();
        self.reopen.start(self.make.clone(), cards, false, opened);
    }

    /// Tries the failed outputs that are retried: each other one here, the cards together on the thread (only a
    /// probe while other cards are on air). True: one is back.
    fn retry_down(&mut self) -> bool {
        let retried = self.down.iter().filter(|(_, e)| e.retried()).map(|(r, _)| r.clone());
        let (cards, others): (Vec<Route>, Vec<Route>) = retried.partition(is_card);
        let mut back = false;
        for route in others {
            let routes = vec![route];
            match self.make.open(&routes) {
                Ok(opened) => {
                    self.back(routes, opened);
                    back = true;
                }
                Err(e) => self.still_down(&routes, e),
            }
        }
        self.reopen.again();
        if !cards.is_empty() {
            let probe = self.list.iter().any(|(r, _)| is_card(r));
            self.reopen.start(self.make.clone(), cards, probe, Cards(vec![]));
        }
        back
    }

    /// Failed outputs that were opened again.
    fn back(&mut self, routes: Vec<Route>, opened: Vec<Box<dyn Output>>) {
        for (route, output) in routes.into_iter().zip(opened) {
            // the route as it is now (what it shows or its trim may have changed meanwhile)
            let Some(i) = self.down.iter().position(|(d, _)| d.sink.is(&route.sink)) else { continue };
            let (route, _) = self.down.remove(i);
            self.add(route, output);
            self.reopen.opened();
        }
        self.reopen.again();
    }

    /// Failed outputs that did not open; a new reason is logged.
    fn still_down(&mut self, routes: &[Route], error: OutputError) {
        let mut said = vec![];
        for (route, why) in self.down.iter_mut().filter(|(d, _)| routes.iter().any(|r| r.sink.is(&d.sink))) {
            if *why != error {
                said.push(format!("still down: {}: {}", describe(route), error));
                *why = error.clone();
            }
        }
        for line in said {
            log::warn!("{}: {}", self.name(), line);
        }
        self.reopen.again();
    }
}
