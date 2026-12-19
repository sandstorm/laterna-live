//! The show's MEs changed while it runs: saved, renamed, started again in place (or the switcher starts again).

use std::sync::Arc;

use laterna_core::api::command::MeCommand;
use parking_lot::Mutex;
use serde_json::Value;

use super::desk::Desk;
use super::routing::{self, Routing};
use super::config::{Ending, MeInfo};
use super::watchdog::{self};
use crate::me::{self, Cmd, MeSettings};
use laterna_core::show::config::MeSpec;

impl Desk {
    /// The show's MEs from now on, saved first. Another number of MEs starts the switcher again (`Ending::Restart`);
    /// otherwise each ME whose name, size, keys, frame rate or window changed is started again in place, with its
    /// routes, and the others go on. If one does not start, the MEs and show.json are as before.
    pub(super) fn set_mes(&mut self, mes: &Value) -> Result<(), String> {
        let renamed = routing::save_mes(&self.routing, &self.show.state, mes)?;
        let config = self.routing.config.clone().ok_or("no config")?;
        let new = match config.read() {
            Ok(c) => c.mes,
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
        let old = self.config.mes.clone();
        let changed: Vec<usize> = (0..new.len()).filter(|&i| (&old[i].name, &old[i].config, &old[i].window) != (&new[i].name, &new[i].config, &new[i].window)).collect();
        self.rename_routes(&renamed);
        for (k, &i) in changed.iter().enumerate() {
            if let Err(e) = self.rebuild(i, new[i].clone()) {
                log::warn!("ME {}: {}; the MEs go back to how they were", new[i].name, e);
                let _ = config.take_back();
                self.show.state.rename_mes(&back(&renamed));
                self.rename_routes(&back(&renamed));
                // ME i is stopped, the ones before it run with their new settings
                let again = self.start_me(i, old[i].clone()).and_then(|_| changed[..k].iter().try_for_each(|&j| self.rebuild(j, old[j].clone())));
                if let Err(e) = again {
                    log::warn!("the MEs as before: {}; starting again", e);
                    *self.shared.ending.lock() = Some(Ending::Restart);
                }
                self.show_mes = config.mes();
                return Err(format!("ME {}: {} (the MEs are as before)", new[i].name, e));
            }
        }
        self.show_mes = config.mes();
        Ok(())
    }

    /// The routes in effect follow renamed MEs (old name, new name).
    pub(super) fn rename_routes(&self, renamed: &[(String, String)]) {
        for r in self.routing.routes.lock().iter_mut() {
            if let Some((_, new)) = renamed.iter().find(|(old, _)| *old == r.me) {
                r.me = new.clone();
            }
        }
    }

    /// ME `i` stops and starts again as `spec`: its outputs closed first (a DeckLink card is free then). Err: it is
    /// stopped (and out of `mes`).
    pub(super) fn rebuild(&mut self, i: usize, spec: MeSpec) -> Result<(), String> {
        self.mes[i].send(Cmd::Window(None));
        drop(self.mes.remove(i));
        self.watchdog = None;
        let r = self.start_me(i, spec);
        self.watchdog = Some(watchdog::start(self.watched()));
        r
    }

    /// ME `i` (stopped) starts as `spec`, with the routes in effect: its program and preview as they were, keys off.
    /// The window side is told (`Switcher::rebuilt`).
    pub(super) fn start_me(&mut self, i: usize, mut spec: MeSpec) -> Result<(), String> {
        spec.routes = self.routing.routes.lock().iter().filter(|r| r.me == spec.name).cloned().collect();
        let settings = MeSettings {
            rate: self.config.rate,
            automix: self.config.automix,
            fps: spec.config.fps.unwrap_or(self.show_fps),
            vsync: self.config.vsync,
            show: self.show.for_me(),
            clock: self.clock.clone(),
            master: self.master == Some(i),
            reader: i,
        };
        let (fps, own_fps, name) = (settings.fps, spec.config.fps.is_some(), spec.name.clone());
        let h = me::start(spec.clone(), self.ports.gl, settings, self.ports.outputs.clone())?;
        h.send(Cmd::Me(MeCommand::Brightness(self.show.state.brightness(&h.name) as f32)));
        let w = &mut self.windows[i];
        w.has |= h.window.is_some();
        w.display = w.display.or(h.window.and_then(|w| w.0));
        let info = MeInfo { name: h.name.clone(), frames: h.frames.clone(), window: h.window, window_open: w.open, fps };
        self.fps[i] = fps;
        self.own_fps[i] = own_fps;
        self.config.mes[i] = spec;
        let mut mes = self.routing.mes.clone();
        mes[i] = (name.clone(), h.sender());
        let o = self.routing.clone();
        let routes = Mutex::new(o.routes.lock().clone());
        self.routing = Arc::new(Routing { mes, routes, config: o.config.clone(), wizard: o.wizard, setup: Default::default() });
        self.shared.mes.lock()[i] = info;
        self.shared.senders.lock()[i] = h.sender();
        self.shared.rebuilt.lock().push(i);
        self.mes.insert(i, h);
        log::info!("ME {}: started again with its new settings", name);
        Ok(())
    }
}

/// Renamed MEs (old, new) the other way round.
pub(super) fn back(renamed: &[(String, String)]) -> Vec<(String, String)> {
    renamed.iter().map(|(old, new)| (new.clone(), old.clone())).collect()
}
