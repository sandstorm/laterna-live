//! Quitting: when the main loop stops, whether the process starts again, and why a run failed.

use std::time::Instant;

use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::routing::route;
use laterna_core::show::settings::WindowMode;
use laterna_switcher::switcher::Ending;

/// When and how the run ends.
pub(super) struct Quit {
    /// Stop the main loop after this frame. Set by Q twice, `--seconds` over, Ctrl+C,
    /// the measuring run done, a relaunch, or a headless test run whose ME stopped.
    requested: bool,
    /// After quitting, start the process again: the switcher asked for it (another number of MEs, a drastic change of the
    /// setup), or another show was opened.
    relaunch: bool,
    /// Why the run failed; the process exits with it. Set when the windows could not open, when an ME stopped in a
    /// headless run, or (a `--seconds` run) when an output was down. `None`: it did not fail.
    error: Option<String>,
    /// `--seconds`: quit this long after the switcher started. Such a run is a test: it fails when an output is down.
    seconds: Option<f64>,
    /// `--headless`: a run without windows is a test run, it fails at once when an ME stops.
    window_mode: WindowMode,
}

impl Quit {
    pub(super) fn new(seconds: Option<f64>, window_mode: WindowMode) -> Quit {
        Quit { requested: false, relaunch: false, error: None, seconds, window_mode }
    }

    /// The main loop stops after this frame.
    pub(super) fn requested(&self) -> bool {
        self.requested
    }

    /// Quit after this frame.
    pub(super) fn request(&mut self) {
        self.requested = true;
    }

    /// The run failed with `error`: quit with it.
    pub(super) fn fail(&mut self, error: String) {
        self.error = Some(error);
        self.requested = true;
    }

    /// The switcher wants to end (`None`: it does not).
    pub(super) fn follow(&mut self, ending: Option<Ending>) {
        match ending {
            Some(Ending::Measured) => self.requested = true,
            Some(Ending::Restart) => self.relaunch = true,
            None => {}
        }
    }

    /// Whether to stop now, before this frame's work: quitting was requested, a relaunch is due, `--seconds` since
    /// `started_at` are over, or Ctrl+C was pressed.
    pub(super) fn due(&mut self, started_at: Instant) -> bool {
        if self.relaunch || crate::process::restart::wants_another_show() {
            crate::process::restart::again();
            self.requested = true;
        }
        let over = self.seconds.is_some_and(|s| started_at.elapsed().as_secs_f64() >= s);
        if over || crate::process::stop::asked() {
            self.requested = true;
        }
        self.requested
    }

    /// A test run's verdict on this round: `s` the switcher's snapshot. Headless, an ME that stopped fails the run at once; with `--seconds` a failed output fails it at
    /// its end. With windows the operator sees it and goes on.
    pub(super) fn judge(&mut self, s: &Snapshot) {
        let stopped = s.mes.iter().find_map(|m| m.view.error.as_ref().map(|e| format!("ME {}: {}", m.name, e)));
        let multiview = &s.outputs.multiview;
        let multiview_down = multiview.error.clone().or_else(|| multiview.down.first().map(|(r, e)| format!("{}: {}", route::describe(r), e)));
        let down = s.mes.iter().find_map(|m| m.view.down.first().map(|(r, e)| format!("ME {}: {}: {}", m.name, route::describe(r), e))).or(multiview_down.map(|e| format!("multiview: {}", e)));
        if let (Some(e), WindowMode::Headless) = (stopped, self.window_mode) {
            self.fail(e);
        } else if self.seconds.is_some() && self.error.is_none() {
            self.error = down;
        }
    }

    /// How the run ended: `Err` with why it failed.
    pub(super) fn result(self) -> Result<(), String> {
        self.error.map_or(Ok(()), Err)
    }
}
