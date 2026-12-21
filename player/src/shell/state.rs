//! `Shell`: the main thread from start to end, in phases: waiting for the window system, running, closed.

use super::live::Live;
use super::options::{Options, Start};
use super::quit::Quit;

/// The main thread of a show.
pub(super) struct Shell {
    /// The command line, as the shell was started with it.
    options: Options,
    /// Where the show is: waiting to start, running, or closed.
    phase: Phase,
    /// When and how the run ends.
    quit: Quit,
}

/// Where the show is.
pub(super) enum Phase {
    /// The switcher waits to start: windows can only be made once winit calls `resumed`.
    Waiting(Start),
    /// The switcher runs.
    Running(Live),
    /// `close` has run (or starting failed): a second close does nothing.
    Closed,
}

impl Shell {
    pub(super) fn new(options: Options, start: Start) -> Shell {
        let quit = Quit::new(options.seconds, options.window_mode);
        Shell { options, phase: Phase::Waiting(start), quit }
    }

    /// Starts the show if it waits, with `start`; a failure ends the run.
    pub(super) fn start(&mut self, start: impl FnOnce(Start, &Options) -> Result<Live, String>) {
        self.phase = match std::mem::replace(&mut self.phase, Phase::Closed) {
            Phase::Waiting(s) => match start(s, &self.options) {
                Ok(live) => Phase::Running(live),
                Err(e) => {
                    self.quit.fail(e);
                    Phase::Closed
                }
            },
            other => other,
        };
    }

    /// Between the event loop's events (`Live::between_frames`), if the show runs.
    pub(super) fn between_frames(&mut self, el: &winit::event_loop::ActiveEventLoop) -> Option<std::time::Instant> {
        match &mut self.phase {
            Phase::Running(live) => live.between_frames(el, &mut self.quit),
            _ => None,
        }
    }

    /// One frame (headless; with windows the multiview's redraw is the frame).
    pub(super) fn frame(&mut self) {
        if let Phase::Running(live) = &mut self.phase {
            live.frame(&mut self.quit);
        }
    }

    /// An event of window `id`, for the running show.
    pub(super) fn window_event(&mut self, id: winit::window::WindowId, event: winit::event::WindowEvent) {
        if let Phase::Running(live) = &mut self.phase {
            live.window_event(id, event, &mut self.quit);
        }
    }

    /// The main loop stops now.
    pub(super) fn quit_requested(&self) -> bool {
        self.quit.requested()
    }

    /// The command line.
    pub(super) fn options(&self) -> &Options {
        &self.options
    }

    /// How the run ended (after `close`): `Err` with why it failed.
    pub(super) fn result(self) -> Result<(), String> {
        self.quit.result()
    }

    /// Lets go of everything, the outputs above all; a second call does nothing.
    pub(super) fn close(&mut self) {
        if let Phase::Running(live) = std::mem::replace(&mut self.phase, Phase::Closed) {
            live.close(self.options.measure_out.as_deref());
        }
    }
}
