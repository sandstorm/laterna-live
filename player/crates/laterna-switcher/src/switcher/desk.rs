//! The command loop's side (`Desk`): everything it carries out commands on, its rounds, the watchdog's view of it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use laterna_core::api::answer::Answers;
use laterna_core::api::command::{Command, SurfaceView, MeId};
use laterna_core::api::handle::CommandInbox;
use laterna_core::api::snapshot::OutputWindowState;
use laterna_core::show::settings::{AlwaysOnTop, EditorReload, WindowMode};
use parking_lot::Mutex;
use serde_json::Value;

use crate::clock::{Clock, ClockThread, FrameRate};
use crate::me::{Cmd, MeHandle};
use crate::show::Show;
use super::config::{Config, Ending, Ports};
use super::measure::Next;
use super::routing::Routing;
use super::switcher::Shared;
use super::watchdog::{Watchdog, Watched};

/// How often the snapshot is published at least (the control surfaces' pace).
pub(super) const PUBLISH: Duration = Duration::from_millis(30);

/// The loop's side: everything it carries out the commands on.
pub(super) struct Desk {
    /// as started (the show's frame rate now: `show_frame_rate`)
    pub(super) config: Config,
    /// the show's frame rate now: the internal clock's, and the MEs' without a rate of their own
    pub(super) show_frame_rate: FrameRate,
    pub(super) ports: Ports,
    pub(super) show: Show,
    pub(super) inbox: CommandInbox,
    /// field order = drop order: the MEs before the clock they may wait for
    pub(super) mes: Vec<MeHandle>,
    /// per ME: its frame rate now, and whether it has one of its own (the show's does not change it)
    pub(super) frame_rates: Vec<FrameRate>,
    pub(super) own_frame_rate: Vec<bool>,
    pub(super) clock: Arc<Clock>,
    pub(super) clock_thread: Option<ClockThread>,
    pub(super) routing: Arc<Routing>,
    /// the ME that advances the show clock (None: the internal clock)
    pub(super) leader: Option<usize>,
    /// counts the window side's frames, for the watchdog
    pub(super) alive: Arc<AtomicU64>,
    /// per ME: its output window
    pub(super) windows: Vec<OutputWindowState>,
    /// the displays connected now
    pub(super) displays: Vec<String>,
    pub(super) surface: SurfaceView,
    /// the latest answers: set by the loop and by the threads it starts for routings, retries and the setup
    pub(super) answers: Arc<Mutex<Answers>>,
    /// the ME control surfaces act on
    pub(super) active_me: MeId,
    pub(super) editor_reload: EditorReload,
    pub(super) always_on_top: AlwaysOnTop,
    /// the MEs as configured (`OutputsView::show_mes`)
    pub(super) show_mes: Option<Value>,
    pub(super) published: Instant,
    pub(super) shared: Arc<Shared>,
    /// counts the loop's rounds, for the watchdog
    pub(super) mark: Arc<AtomicU64>,
    pub(super) watchdog: Option<Watchdog>,
}

impl Desk {
    pub(super) fn run(&mut self) {
        while !self.shared.quit.load(Ordering::Relaxed) {
            self.mark.fetch_add(0x100, Ordering::Relaxed);
            let asked = self.carry_out_commands();
            let fps = self.shared.show_frame_rate.lock().take();
            if let Some(fps) = fps {
                self.set_show_frame_rate(fps);
            }
            self.measure_step();
            self.keep_on_air();
            // shader folders reload like a save in the editor
            for id in self.show.changed_shaders() {
                self.route_saved(&id);
            }
            if asked || self.published.elapsed() >= PUBLISH {
                self.publish();
            }
        }
        self.close();
    }

    /// Waits for commands until the next snapshot is due and carries them out; whether there were any.
    fn carry_out_commands(&mut self) -> bool {
        let first = self.inbox.wait(PUBLISH.saturating_sub(self.published.elapsed()));
        let commands: Vec<Command> = first.into_iter().chain(self.inbox.commands()).collect();
        let asked = !commands.is_empty();
        let measuring = self.shared.measure.lock().is_some();
        for command in commands {
            // a measuring run alone switches
            if !(measuring && matches!(command, Command::Me(..))) {
                self.command(command);
            }
        }
        asked
    }

    /// What is on air is kept, also when it changed without a command (automix, a script).
    fn keep_on_air(&self) {
        for me in &self.mes {
            if let Some(on) = me.view().on_air() {
                self.show.state.set_on_air(&me.name, on);
            }
        }
    }

    /// The watchdog first; the state written; the MEs' outputs closed; the clock last (an ME that follows it waits
    /// for its ticks).
    pub(super) fn close(&mut self) {
        self.watchdog = None;
        self.show.state.flush();
        log::info!("quitting: closing the outputs");
        self.mes.clear();
        log::info!("outputs closed");
        self.clock_thread = None;
    }

    pub(super) fn command(&mut self, command: Command) {
        match command {
            Command::Me(MeId(me), command) => self.me_command(me, command),
            Command::Values(id, command) => self.values(id, command),
            Command::Outputs(command) => self.outputs_command(command),
            Command::Show(command) => self.show_command(command),
        }
    }

    /// What the watchdog looks at: the MEs, this loop, the window side.
    pub(super) fn watched(&self) -> Vec<Watched> {
        let mut watched: Vec<Watched> = self.mes.iter().map(|me| Watched { name: me.name.clone(), mark: me.frames.mark.clone(), view: Some(me.views.clone()) }).collect();
        watched.push(Watched { name: "commands".into(), mark: self.mark.clone(), view: None });
        if self.config.window_mode == WindowMode::Windows {
            watched.push(Watched { name: "multiview".into(), mark: self.alive.clone(), view: None });
        }
        watched
    }

    /// A saved scene (its id) goes to every ME.
    pub(super) fn route_saved(&self, id: &str) {
        for me in &self.mes {
            me.send(Cmd::Saved { scene: id.to_string(), reload: self.editor_reload });
        }
    }

    /// A measuring run's next move.
    pub(super) fn measure_step(&mut self) {
        let snapshot = self.inbox.handle().snapshot();
        let next = match self.shared.measure.lock().as_mut() {
            Some(measure) => (measure.me, measure.step(&snapshot)),
            None => return,
        };
        match next {
            (_, Next::Wait) => {}
            (me, Next::Command(command)) => self.me_command(me, command),
            (_, Next::Say(text)) => log::info!("{}", text),
            (_, Next::Done) => *self.shared.ending.lock() = Some(Ending::Measured),
        }
    }
}

/// An answer kept for the next snapshot (`Answers::with_*`).
pub(super) fn record(answers: &Mutex<Answers>, with: impl FnOnce(Answers) -> Answers) {
    let mut kept = answers.lock();
    *kept = with(std::mem::take(&mut *kept));
}
