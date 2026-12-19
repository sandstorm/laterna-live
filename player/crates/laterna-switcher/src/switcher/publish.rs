//! The snapshot published after each batch of commands.

use std::time::Instant;

use laterna_core::api::snapshot::{MeSnapshot, OutputsView, SceneInfo, SetupView, Snapshot};

use super::desk::Desk;

impl Desk {
    /// The snapshot of everything as it is now.
    pub(super) fn publish(&mut self) {
        self.published = Instant::now();
        let show = &self.show;
        let scenes = show.catalog.scenes();
        let per_frame = show.state.per_frame();
        let groups = show.catalog.groups();
        let info = scenes
            .iter()
            .map(|e| SceneInfo {
                kind: show.sources.loader().kind(&e.file),
                params: show.controls.param_defs(&e.id),
                params_known: show.controls.params_known(&e.id),
                follow_values: show.controls.follow_values(&e.id),
                hues: show.controls.hues(&e.id),
                restart: per_frame.restart(e, groups),
                note: show.sources.note(&e.id),
                cost: show.costs.get(&e.id),
            })
            .collect();
        let mes = self
            .mes
            .iter()
            .enumerate()
            .map(|(i, h)| MeSnapshot {
                name: h.name.clone(),
                size: (h.frames.width, h.frames.height),
                view: h.view(),
                bank: show.state.bank(&h.name),
                window: self.windows.get(i).copied(),
            })
            .collect();
        let o = &self.routing;
        self.owner.publish(Snapshot {
            mes,
            active: self.active,
            groups: groups.to_vec(),
            info,
            per_frame,
            beat: show.beat.view(),
            log: (self.ports.log)(40),
            reload_on_air: self.reload_on_air,
            on_top: self.on_top,
            multiview: self.config.multiview,
            outputs: OutputsView {
                routes: o.routes.lock().clone(),
                displays: self.displays.clone(),
                fps: self.show_fps,
                show_mes: self.show_mes.clone(),
                setup: o.wizard.map(|_| SetupView { running: o.setup.running(), off_air: o.setup.off_air() }),
            },
            controller: self.controller.clone(),
            scenes,
            state: show.state.shared(),
        });
    }
}
