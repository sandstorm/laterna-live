//! The snapshot published after each batch of commands.

use std::time::Instant;

use laterna_core::api::command::BankId;
use laterna_core::api::snapshot::{MeSnapshot, OutputsView, SceneInfo, Snapshot};
use laterna_core::show::catalog::Scene;
use laterna_core::show::state::PerFrame;

use super::desk::Desk;
use super::me_slot::MeSlot;

impl Desk {
    /// The snapshot of everything as it is now.
    pub(super) fn publish(&mut self) {
        self.published = Instant::now();
        let show = &self.show;
        let (scenes, per_frame) = (show.catalog.scenes(), show.state.per_frame());
        self.inbox.publish(Snapshot {
            mes: self.me_snapshots(),
            active_me: self.operator.active_me,
            groups: show.catalog.groups().to_vec(),
            info: self.scene_infos(&scenes, &per_frame),
            per_frame,
            beat: show.beat.view(),
            log: (self.ports.log)(40),
            editor_reload: self.operator.editor_reload,
            always_on_top: self.operator.always_on_top,
            window_mode: self.config.window_mode,
            outputs: self.outputs_view(),
            surface: self.operator.surface.clone(),
            answers: self.answers.lock().clone(),
            scenes,
            state: show.state.shared(),
        });
    }

    /// Per scene, in the catalog's order: what the show knows about it beside the catalog.
    fn scene_infos(&self, scenes: &[Scene], per_frame: &PerFrame) -> Vec<SceneInfo> {
        let show = &self.show;
        let groups = show.catalog.groups();
        let info = |scene: &Scene| SceneInfo {
            kind: show.sources.loader().kind(&scene.file),
            params: show.controls.param_defs(&scene.id),
            params_known: show.controls.params_known(&scene.id),
            animation_values: show.controls.animation_values(&scene.id),
            hues: show.controls.hues(&scene.id),
            auto_restart: per_frame.auto_restart(scene, groups),
            note: show.sources.note(&scene.id),
            cost: show.costs.get(&scene.id),
        };
        scenes.iter().map(info).collect()
    }

    fn me_snapshots(&self) -> Vec<MeSnapshot> {
        let snapshot = |slot: &MeSlot| {
            let me = slot.me.as_ref()?;
            Some(MeSnapshot {
                name: me.name.clone(),
                size: (me.frames.width, me.frames.height),
                view: me.view(),
                bank: BankId(self.show.state.bank(&me.name) as u8),
                window: Some(slot.window),
            })
        };
        self.mes.iter().filter_map(snapshot).collect()
    }

    fn outputs_view(&self) -> OutputsView {
        let routing = &self.routing;
        OutputsView {
            routes: routing.routes.lock().clone(),
            displays: self.operator.displays.clone(),
            frame_rate: self.clock.frame_rate(),
            show_mes: self.show_mes.clone(),
            setup: routing.wizard.map(|_| routing.setup.view()),
        }
    }
}
