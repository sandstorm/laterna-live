//! The command loop's side (`Desk`): everything it carries out commands on, its rounds, the watchdog's view of it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use laterna_core::api::answer::Answers;
use laterna_core::api::command::{Command, ControllerView, MeId};
use laterna_core::api::handle::Owner;
use laterna_core::api::snapshot::OutputWindow;
use parking_lot::Mutex;
use serde_json::Value;

use crate::clock::{Clock, ClockThread, Rate};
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
    /// as started (the show's frame rate now: `show_fps`)
    pub(super) config: Config,
    /// the show's frame rate now: the internal clock's, and the MEs' without a rate of their own
    pub(super) show_fps: Rate,
    pub(super) ports: Ports,
    pub(super) show: Show,
    pub(super) owner: Owner,
    /// field order = drop order: the MEs before the clock they may wait for
    pub(super) mes: Vec<MeHandle>,
    /// per ME: its frame rate now, and whether it has one of its own (the show's does not change it)
    pub(super) fps: Vec<Rate>,
    pub(super) own_fps: Vec<bool>,
    pub(super) clock: Arc<Clock>,
    pub(super) clock_thread: Option<ClockThread>,
    pub(super) routing: Arc<Routing>,
    /// the ME that advances the show clock (None: the internal clock)
    pub(super) master: Option<usize>,
    /// counts the window side's frames, for the watchdog
    pub(super) alive: Arc<AtomicU64>,
    /// per ME: its output window
    pub(super) windows: Vec<OutputWindow>,
    /// the displays connected now
    pub(super) displays: Vec<String>,
    pub(super) controller: ControllerView,
    /// the latest answers: set by the loop and by the threads it starts for routings, retries and the setup
    pub(super) answers: Arc<Mutex<Answers>>,
    /// the ME control surfaces act on
    pub(super) active: usize,
    pub(super) reload_on_air: bool,
    pub(super) on_top: bool,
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
            let first = self.owner.wait(PUBLISH.saturating_sub(self.published.elapsed()));
            let commands: Vec<Command> = first.into_iter().chain(self.owner.commands()).collect();
            let asked = !commands.is_empty();
            let measuring = self.shared.measure.lock().is_some();
            for c in commands {
                // a measuring run alone switches
                if measuring && matches!(c, Command::Me(..)) {
                    continue;
                }
                self.command(c);
            }
            self.measure_step();
            // what is on air is kept, also when it changed without a command (automix, a script)
            for h in &self.mes {
                let on = h.view().on();
                if let Some(on) = on {
                    self.show.state.set_last_on(&h.name, on);
                }
            }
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

    pub(super) fn command(&mut self, c: Command) {
        match c {
            Command::Me(MeId(me), c) => self.me_command(me, c),
            Command::Values(id, c) => self.values(id, c),
            Command::Outputs(c) => self.outputs_command(c),
            Command::Show(c) => self.show_command(c),
        }
    }

    /// What the watchdog looks at: the MEs, this loop, the window side.
    pub(super) fn watched(&self) -> Vec<Watched> {
        let mut w: Vec<Watched> = self.mes.iter().map(|h| Watched { name: h.name.clone(), mark: h.frames.mark.clone(), view: Some(h.views.clone()) }).collect();
        w.push(Watched { name: "commands".into(), mark: self.mark.clone(), view: None });
        if self.config.multiview {
            w.push(Watched { name: "multiview".into(), mark: self.alive.clone(), view: None });
        }
        w
    }

    /// A saved scene (its id) goes to every ME.
    pub(super) fn route_saved(&self, id: &str) {
        for h in &self.mes {
            h.send(Cmd::Saved(if self.reload_on_air { format!("pgm:{}", id) } else { id.to_string() }));
        }
    }

    /// A measuring run's next move.
    pub(super) fn measure_step(&mut self) {
        let snapshot = self.owner.handle().snapshot();
        let next = match self.shared.measure.lock().as_mut() {
            Some(m) => (m.me, m.step(&snapshot)),
            None => return,
        };
        match next {
            (_, Next::Wait) => {}
            (me, Next::Command(c)) => self.me_command(me, c),
            (_, Next::Say(s)) => log::info!("{}", s),
            (_, Next::Done) => *self.shared.ending.lock() = Some(Ending::Measured),
        }
    }
}

/// An answer kept for the next snapshot (`Answers::with_*`).
pub(super) fn record(answers: &Mutex<Answers>, with: impl FnOnce(Answers) -> Answers) {
    let mut a = answers.lock();
    *a = with(std::mem::take(&mut *a));
}
