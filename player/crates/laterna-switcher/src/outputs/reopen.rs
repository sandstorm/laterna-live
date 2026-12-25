//! Opening a thread's failed outputs again by itself (`Outputs::retry_step`): when the next try is due, and the thread that
//! opens DeckLink cards (a card takes a second or more to open or close; the thread goes on meanwhile).

use std::sync::Arc;
use std::time::{Duration, Instant};

use laterna_core::api::me_view::RetryIn;
use laterna_core::ports::{Output, OutputError, OutputFactory};
use laterna_core::show::routing::route::Route;

/// Between two tries.
const WAIT: Duration = Duration::from_secs(3);
/// An output that fails again within this time after it was opened: the wait doubles each time, up to MAX_WAIT (every
/// failure costs the thread a moment, and opening one card restarts its others).
const STABLE: Duration = Duration::from_secs(60);
const MAX_WAIT: Duration = Duration::from_secs(60);

/// DeckLink outputs on their way between the presenting thread and the one that opens and closes them.
pub struct Cards(pub Vec<Box<dyn Output>>);
// only DeckLink outputs without GL objects (just opened, or after `close`), which may change threads
unsafe impl Send for Cards {}

/// What an attempt on the thread came to.
pub struct Attempt {
    pub routes: Vec<Route>,
    /// only tried whether the failed ones open; the thread's other cards are still on air
    pub probe: bool,
    pub opened: Result<Cards, OutputError>,
}

struct Job {
    routes: Vec<Route>,
    probe: bool,
    thread: std::thread::JoinHandle<Result<Cards, OutputError>>,
}

#[derive(Default)]
pub struct Reopen {
    wait: Option<Duration>,
    at: Option<Instant>,
    opened: Option<Instant>,
    job: Option<Job>,
}

impl Reopen {
    /// An output failed while it ran.
    pub fn failed(&mut self) {
        let flapping = self.opened.take().is_some_and(|t| t.elapsed() < STABLE);
        self.wait = flapping.then(|| (self.wait.unwrap_or(WAIT) * 2).min(MAX_WAIT));
        self.again();
    }
    /// An output was opened.
    pub fn opened(&mut self) {
        self.opened = Some(Instant::now());
    }
    /// The next try after the wait.
    pub fn again(&mut self) {
        self.at = Some(Instant::now() + self.wait.unwrap_or(WAIT));
    }
    /// The next try now (the operator asks for it).
    pub fn now(&mut self) {
        self.wait = None;
        self.at = Some(Instant::now());
    }
    /// Nothing is down.
    pub fn idle(&mut self) {
        self.at = None;
    }
    /// Something is down: the next try after the wait, unless one is set already.
    pub fn down(&mut self) {
        if self.at.is_none() {
            self.again();
        }
    }
    /// A try is due now (none while one runs).
    pub fn due(&self) -> bool {
        self.job.is_none() && self.at.is_some_and(|t| Instant::now() >= t)
    }
    /// When the next try comes.
    pub fn retry_in(&self) -> RetryIn {
        match (&self.job, self.at) {
            (None, Some(t)) if t > Instant::now() => RetryIn::After(t - Instant::now()),
            _ => RetryIn::Now,
        }
    }

    /// Closes `close`, then opens `routes` together, on a thread; `finished` has the result.
    pub fn start(&mut self, make: Arc<dyn OutputFactory>, routes: Vec<Route>, probe: bool, close: Cards) {
        let r = routes.clone();
        let thread = std::thread::Builder::new().name("reopen outputs".into()).spawn(move || {
            drop(close);
            make.open(&r).map(Cards)
        });
        match thread {
            Ok(thread) => self.job = Some(Job { routes, probe, thread }),
            Err(_) => self.again(),
        }
    }

    pub fn finished(&mut self) -> Option<Attempt> {
        let j = self.job.take_if(|j| j.thread.is_finished())?;
        let opened = j.thread.join().unwrap_or_else(|_| Err(OutputError::Retry("opening it crashed".into())));
        Some(Attempt { routes: j.routes, probe: j.probe, opened })
    }

    /// Waits for an attempt that is running and closes what it opened (the routing changes, the thread ends).
    pub fn settle(&mut self) {
        if let Some(j) = self.job.take() {
            let _ = j.thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whole seconds until the next try (0: now).
    fn seconds(r: &Reopen) -> u64 {
        match r.retry_in() {
            RetryIn::After(wait) => wait.as_secs_f64().ceil() as u64,
            RetryIn::Now => 0,
        }
    }

    #[test]
    fn waits_longer_for_one_that_keeps_failing() {
        let mut r = Reopen::default();
        r.down();
        assert!(!r.due(), "the first failure: after the wait");
        assert_eq!(seconds(&r), 3);
        for s in [3, 6, 12, 24, 48, 60, 60] {
            r.failed();
            assert_eq!(seconds(&r), s);
            r.opened();
        }
        r.now();
        assert!(r.due());
        r.failed();
        r.failed();
        assert_eq!(seconds(&r), 3, "not opened in between: the usual wait");
    }
}
