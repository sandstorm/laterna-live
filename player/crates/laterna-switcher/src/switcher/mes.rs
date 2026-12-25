//! An ME gets other settings while the show runs: saved, renamed, started again in place.

use std::sync::Arc;

use laterna_core::api::command::RouteRequest;
use laterna_show_mixing::MeCommand;
use super::automix::new_automix;
use laterna_core::show::routing::me_edit::{MeEdit, PictureSide};
use laterna_core::ports::ConfigStore;
use laterna_show_types::ids::MeName;
use laterna_core::show::config::MeSpec;
use laterna_core::show::routing::surface;

use crate::frames::Frames;
use crate::me::{self, Cmd, MeSettings};
use crate::multiview;
use crate::outputs::Presenter;
use super::config::{Ending, MeInfo};
use super::desk::Desk;
use super::routing::{self, Routing};

impl Desk {
    /// The MEs as they are, as a request for others names them.
    pub(super) fn mes_now(&self) -> Vec<MeEdit> {
        let infos = self.shared.mes.lock();
        let now = |(spec, info): (&MeSpec, &MeInfo)| MeEdit {
            was: Some(spec.name.clone()),
            name: spec.name.clone(),
            width: PictureSide::new(info.frames.width),
            height: PictureSide::new(info.frames.height),
            dsks: spec.config.dsks,
            frame_rate: spec.config.frame_rate,
        };
        self.config.mes.iter().zip(infos.iter()).map(now).collect()
    }

    /// ME `i`, the only one `request` changes, starts again in place with its new settings, saved first together with the new
    /// routing; the others go on. Its outputs are those it had, with the sections asked for (they fit its new size): what else
    /// the routing changes is applied afterwards. If it does not start, the ME, its name and show.json are as before.
    pub(super) fn change_me(&mut self, i: usize, request: &RouteRequest, config: &dyn ConfigStore) -> Result<(), String> {
        let renamed = config.save_for_restart(&request.routes, request.surfaces.as_deref().unwrap_or_default(), request.frame_rate, request.mes.as_deref())?;
        let new = match config.read() {
            Ok(saved) => saved.mes[i].clone(),
            Err(e) => {
                let _ = config.take_back();
                return Err(e);
            }
        };
        let (old, routes) = (self.config.mes[i].clone(), self.routing.routes.lock().clone());
        self.state.rename_mes(&renamed);
        let surfaces = self.routing.surfaces.lock().clone();
        *self.routing.routes.lock() = routing::adjusted(&routing::on_new_names(&routes, &renamed), &request.routes);
        *self.routing.surfaces.lock() = request.surfaces.clone().unwrap_or_else(|| surface::on_new_names(&surfaces, &renamed));
        let name = new.name.clone();
        let started = self.rebuild(i, new);
        if let Err(e) = &started {
            log::warn!("ME {}: {}; it goes back to how it was", name, e);
            let _ = config.take_back();
            self.state.rename_mes(&back(&renamed));
            *self.routing.routes.lock() = routes;
            *self.routing.surfaces.lock() = surfaces;
            self.restore_me(i, old);
        }
        self.show_mes = config.mes();
        started.map_err(|e| format!("ME {}: {} (all is as before)", name, e))
    }

    /// ME `i`, stopped, starts again as it was; if that fails too, the switcher starts again.
    fn restore_me(&mut self, i: usize, old: MeSpec) {
        if let Err(e) = self.start_me(i, old) {
            log::warn!("the ME as before: {}; starting again", e);
            *self.shared.ending.lock() = Some(Ending::Restart);
        }
    }

    /// ME `i` stops and starts again as `spec`: its outputs closed first (a DeckLink card is free then). Err: it is
    /// stopped (its slot without a thread).
    pub(super) fn rebuild(&mut self, i: usize, spec: MeSpec) -> Result<(), String> {
        drop(self.mes[i].me.take());
        self.watchdog.stop();
        let started = self.start_me(i, spec);
        self.watch();
        started
    }

    /// ME `i` (stopped) starts as `spec`, with the routes in effect: its program and preview as they were, keys off.
    /// The multiview gets its new frames.
    pub(super) fn start_me(&mut self, i: usize, mut spec: MeSpec) -> Result<(), String> {
        spec.routes = self.routing.routes.lock().iter().filter(|r| r.shows_me(&spec.name)).cloned().collect();
        let settings = self.me_settings(i, &spec);
        let (fps, own_frame_rate, name) = (settings.frame_rate, spec.config.frame_rate.is_some(), spec.name.clone());
        let handle = me::start(spec.clone(), self.ports.gl, settings, self.ports.outputs.clone())?;
        handle.send(Cmd::Me(MeCommand::Brightness { brightness: self.state.brightness(&handle.name) }));
        let slot = &mut self.mes[i];
        let info = MeInfo { name: handle.name.clone(), frames: handle.frames.clone() };
        (slot.frame_rate, slot.own_frame_rate) = (fps, own_frame_rate);
        self.config.mes[i] = spec;
        self.routing = Arc::new(with_presenter(&self.routing, i, handle.presenter()));
        self.shared.mes.lock()[i] = info;
        *self.shared.presenters.lock() = self.routing.presenters.clone();
        if let Ok(multiview) = &self.multiview {
            let frames: Vec<Arc<Frames>> = self.shared.mes.lock().iter().map(|me| me.frames.clone()).collect();
            multiview.send(multiview::Cmd::Frames(frames));
        }
        self.mes[i].automix = new_automix(&handle.name, self.config.automix);
        self.mes[i].me = Some(handle);
        log::info!("ME {}: started again with its new settings", name);
        Ok(())
    }

    fn me_settings(&self, i: usize, spec: &MeSpec) -> MeSettings {
        MeSettings {
            transition_rate: self.config.transition_rate,
            frame_rate: spec.config.frame_rate.unwrap_or(self.clock.frame_rate()),
            vsync: self.config.vsync,
            show: self.me_reads(&spec.name),
            clock: self.clock.clock().clone(),
            clock_role: self.clock.role(i),
            reader: i,
            presented_windows: self.shared.presented_windows.clone(),
        }
    }
}

/// `routing` with ME `i` replaced: the same routes, surfaces and lock; the setup starts from nothing.
fn with_presenter(routing: &Routing, i: usize, me: Presenter) -> Routing {
    let mut presenters = routing.presenters.clone();
    presenters[i] = me;
    let (routes, surfaces, applying) = (routing.routes.clone(), routing.surfaces.clone(), routing.applying.clone());
    Routing { presenters, routes, surfaces, applying, config: routing.config.clone(), wizard: routing.wizard, setup: Default::default() }
}

/// Renamed MEs (old, new) the other way round.
pub(super) fn back(renamed: &[(MeName, MeName)]) -> Vec<(MeName, MeName)> {
    renamed.iter().map(|(old, new)| (new.clone(), old.clone())).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::sync::Arc;

    use laterna_core::show::routing::route::{Route, Sink};

    use super::super::routing::tests::routing_with;
    use super::*;

    /// An apply still running with the routing before an ME's new start holds the same lock and sees the same routes.
    #[test]
    fn a_new_start_shares_the_routing() {
        let routing = routing_with("A", channel().0);
        let again = with_presenter(&routing, 0, routing.presenters[0].clone());
        assert!(Arc::ptr_eq(&routing.applying, &again.applying));
        *again.routes.lock() = vec![Route::program(Sink::Syphon("x".into()), &"A".into())];
        assert_eq!(routing.routes.lock().len(), 1);
    }
}
