//! The snapshot published after each batch of commands.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::snapshot::{MeSnapshot, MultiviewView, OutputsView, SceneInfo, Snapshot};
use laterna_core::show::catalog::Scene;
use laterna_core::show::state::{PerFrame, ShowState};

use super::desk::Desk;
use super::me_slot::MeSlot;

impl Desk {
    /// The snapshot of everything as it is now.
    pub(super) fn publish(&mut self) {
        self.published = Instant::now();
        self.music.set_held_by(self.timelines.songs_on_air().cloned());
        let (scenes, per_frame) = (self.catalog.scenes(), self.state.per_frame());
        self.inbox.publish(Snapshot {
            mes: self.me_snapshots(),
            active_me: self.operator.active_me,
            groups: self.catalog.groups().to_vec(),
            info: self.scene_infos(&scenes, &per_frame),
            per_frame,
            beat: self.beat.view(),
            timelines: self.timelines.views(self.clock.clock().seconds()),
            edited_timeline: self.operator.edited_timeline(self.published),
            edited_view: self.operator.edited_view(self.published),
            songs: Arc::new(self.songs.view()),
            music: self.music.view(self.clock.clock().seconds()),
            sound: self.sound.view(),
            log: (self.ports.log)(40),
            mode: self.operator.mode,
            editor_reload: self.operator.editor_reload,
            window_mode: self.config.window_mode,
            outputs: self.outputs_view(),
            controller: self.reported.controller.clone(),
            speed_editor: self.reported.speed_editor.view(&self.reported.speed_editor_input, self.published),
            render_job: self.reported.render_job.clone(),
            answers: self.answers.lock().clone(),
            scenes,
            state: self.shown_state(),
        });
    }

    /// The state as controllers show it: the selected scene in the colours the active ME keeps.
    fn shown_state(&self) -> Arc<ShowState> {
        let state = self.state.shared();
        let Some(id) = state.selected() else { return state };
        let Some((_, palette)) = self.kept_colors(id) else { return state };
        let shown = self.controls.controls_in(&palette, id);
        Arc::new((*state).clone().with_controls(id, |_| shown))
    }

    /// Per scene, in the catalog's order: what the show knows about it beside the catalog.
    fn scene_infos(&self, scenes: &[Scene], per_frame: &PerFrame) -> Vec<SceneInfo> {
        let groups = self.catalog.groups();
        let palette = |scene: &Scene| self.kept_colors(&scene.id).map(|(_, palette)| palette);
        let info = |scene: &Scene| {
            let params = self.controls.param_defs(&scene.id);
            SceneInfo {
                kind: self.sources.loader().kind(&scene.file),
                camera: laterna_algo_camera::CameraNames::of(params.iter().map(|param| param.name.as_str())).is_some(),
                params,
                params_known: self.controls.params_known(&scene.id),
                animation_values: self.controls.animation_values(&scene.id, palette(scene).as_deref()),
                hues: self.controls.hues(&scene.id, palette(scene).as_deref()),
                usually_restarts: per_frame.usually_restarts(scene, &groups),
                note: self.sources.note(&scene.id),
                cost: self.costs.get(&scene.id),
            }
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
                automix: slot.automix.settings(),
                bank: self.operator.bank(&me.name),
            })
        };
        self.mes.iter().filter_map(snapshot).collect()
    }

    fn outputs_view(&self) -> OutputsView {
        let routing = &self.routing;
        OutputsView {
            routes: routing.routes.lock().clone(),
            revision: self.routing_revision,
            surfaces: routing.surfaces.lock().clone(),
            multiview: match &self.multiview {
                Ok(multiview) => multiview.view(),
                Err(e) => MultiviewView { error: Some(e.clone()), ..Default::default() },
            },
            displays: self.reported.displays.clone(),
            frame_rate: self.clock.frame_rate(),
            show_mes: self.show_mes.clone(),
            setup: routing.wizard.map(|_| routing.setup.view()),
        }
    }
}
