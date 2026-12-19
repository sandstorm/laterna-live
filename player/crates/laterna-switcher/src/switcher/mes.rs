//! The show's MEs changed while it runs: saved, renamed, started again in place (or the switcher starts again).

use std::sync::Arc;

use laterna_core::api::command::{MeCommand, MeEdit};
use laterna_core::ports::ConfigStore;
use laterna_core::show::config::{MeName, MeSpec};
use parking_lot::Mutex;

use crate::clock::ClockRole;
use crate::me::{self, Cmd, MeSettings};
use super::config::{Ending, MeInfo};
use super::desk::Desk;
use super::routing::{self, Routing};
use super::watchdog;

impl Desk {
    /// The show's MEs from now on, saved first. Another number of MEs starts the switcher again (`Ending::Restart`);
    /// otherwise each ME whose name, size, keys, frame rate or window changed is started again in place, with its
    /// routes, and the others go on. If one does not start, the MEs and show.json are as before.
    pub(super) fn set_mes(&mut self, mes: &[MeEdit]) -> Result<(), String> {
        let renamed = routing::save_mes(&self.routing, &self.show.state, mes)?;
        let config = self.routing.config.clone().ok_or("no config")?;
        let new = match config.read() {
            Ok(saved) => saved.mes,
            Err(e) => {
                let _ = config.take_back();
                self.show.state.rename_mes(&back(&renamed));
                return Err(e);
            }
        };
        if new.len() != self.mes.len() {
            *self.shared.ending.lock() = Some(Ending::Restart);
            return Ok(());
        }
        self.rename_routes(&renamed);
        let result = self.rebuild_changed(&new, &renamed, &*config);
        self.show_mes = config.mes();
        result
    }

    /// Starts again each ME whose settings `new` changes. When one does not start, show.json, the names and the MEs
    /// go back to how they were.
    fn rebuild_changed(&mut self, new: &[MeSpec], renamed: &[(MeName, MeName)], config: &dyn ConfigStore) -> Result<(), String> {
        let old = self.config.mes.clone();
        let settings = |spec: &MeSpec| (spec.name.clone(), spec.config.clone(), spec.window.clone());
        let changed: Vec<usize> = (0..new.len()).filter(|&i| settings(&old[i]) != settings(&new[i])).collect();
        for (k, &i) in changed.iter().enumerate() {
            if let Err(e) = self.rebuild(i, new[i].clone()) {
                log::warn!("ME {}: {}; the MEs go back to how they were", new[i].name, e);
                let _ = config.take_back();
                self.show.state.rename_mes(&back(renamed));
                self.rename_routes(&back(renamed));
                self.restore_mes(&old, i, &changed[..k]);
                return Err(format!("ME {}: {} (the MEs are as before)", new[i].name, e));
            }
        }
        Ok(())
    }

    /// ME `failed` is stopped, the ones `done` before it run with their new settings: all start again as `old`; if
    /// that fails too, the switcher starts again.
    fn restore_mes(&mut self, old: &[MeSpec], failed: usize, done: &[usize]) {
        let again = self.start_me(failed, old[failed].clone()).and_then(|_| done.iter().try_for_each(|&i| self.rebuild(i, old[i].clone())));
        if let Err(e) = again {
            log::warn!("the MEs as before: {}; starting again", e);
            *self.shared.ending.lock() = Some(Ending::Restart);
        }
    }

    /// The routes in effect follow renamed MEs (old name, new name).
    pub(super) fn rename_routes(&self, renamed: &[(MeName, MeName)]) {
        for route in self.routing.routes.lock().iter_mut() {
            if let Some((_, new)) = renamed.iter().find(|(old, _)| *old == route.me) {
                route.me = new.clone();
            }
        }
    }

    /// ME `i` stops and starts again as `spec`: its outputs closed first (a DeckLink card is free then). Err: it is
    /// stopped (and out of `mes`).
    pub(super) fn rebuild(&mut self, i: usize, spec: MeSpec) -> Result<(), String> {
        self.mes[i].send(Cmd::Window(None));
        drop(self.mes.remove(i));
        self.watchdog = None;
        let started = self.start_me(i, spec);
        self.watchdog = Some(watchdog::start(self.watched()));
        started
    }

    /// ME `i` (stopped) starts as `spec`, with the routes in effect: its program and preview as they were, keys off.
    /// The window side is told (`Switcher::rebuilt`).
    pub(super) fn start_me(&mut self, i: usize, mut spec: MeSpec) -> Result<(), String> {
        spec.routes = self.routing.routes.lock().iter().filter(|r| r.me == spec.name).cloned().collect();
        let settings = self.me_settings(i, &spec);
        let (fps, own_frame_rate, name) = (settings.frame_rate, spec.config.frame_rate.is_some(), spec.name.clone());
        let handle = me::start(spec.clone(), self.ports.gl, settings, self.ports.outputs.clone())?;
        handle.send(Cmd::Me(MeCommand::Brightness(self.show.state.brightness(&handle.name))));
        let window = &mut self.windows[i];
        window.has |= handle.window.is_some();
        window.display = window.display.or(handle.window.and_then(|w| w.display));
        let info = MeInfo { name: handle.name.clone(), frames: handle.frames.clone(), window: handle.window, window_open: window.open, frame_rate: fps };
        self.frame_rates[i] = fps;
        self.own_frame_rate[i] = own_frame_rate;
        self.config.mes[i] = spec;
        self.routing = Arc::new(with_sender(&self.routing, i, name.clone(), handle.sender()));
        self.shared.mes.lock()[i] = info;
        self.shared.senders.lock()[i] = handle.sender();
        self.shared.rebuilt.lock().push(i);
        self.mes.insert(i, handle);
        log::info!("ME {}: started again with its new settings", name);
        Ok(())
    }

    fn me_settings(&self, i: usize, spec: &MeSpec) -> MeSettings {
        MeSettings {
            transition_rate: self.config.transition_rate,
            automix: self.config.automix,
            frame_rate: spec.config.frame_rate.unwrap_or(self.show_frame_rate),
            vsync: self.config.vsync,
            show: self.show.for_me(),
            clock: self.clock.clone(),
            clock_role: if self.leader == Some(i) { ClockRole::Leader } else { ClockRole::Follower },
            reader: i,
        }
    }
}

/// `routing` with ME `i`'s name and command channel replaced; the setup starts from nothing.
fn with_sender(routing: &Routing, i: usize, name: MeName, sender: std::sync::mpsc::Sender<Cmd>) -> Routing {
    let mut mes = routing.mes.clone();
    mes[i] = (name, sender);
    let routes = Mutex::new(routing.routes.lock().clone());
    Routing { mes, routes, config: routing.config.clone(), wizard: routing.wizard, setup: Default::default() }
}

/// Renamed MEs (old, new) the other way round.
pub(super) fn back(renamed: &[(MeName, MeName)]) -> Vec<(MeName, MeName)> {
    renamed.iter().map(|(old, new)| (new.clone(), old.clone())).collect()
}
