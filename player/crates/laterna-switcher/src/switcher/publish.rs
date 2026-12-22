//! The snapshot published after each batch of commands.

use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::BankId;
use laterna_core::api::snapshot::{MeSnapshot, MultiviewView, OutputsView, SceneInfo, Snapshot};
use laterna_core::show::catalog::Scene;
use laterna_core::show::state::{PerFrame, ShowState};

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
            timelines: self.timelines.views(self.clock.clock().seconds()),
            edited_timeline: self.operator.edited_timeline(self.published),
            edited_view: self.operator.edited_view(self.published),
            songs: Arc::new(show.songs.view()),
            music: self.music.view(self.clock.clock().seconds(), self.timelines.songs_on_air()),
            sound: show.sound.view(),
            log: (self.ports.log)(40),
            mode: self.operator.mode,
            editor_reload: self.operator.editor_reload,
            window_mode: self.config.window_mode,
            outputs: self.outputs_view(),
            surface: self.operator.surface.clone(),
            speed_editor: self.operator.speed_editor.view(&self.operator.speed_editor_input, self.published),
            render_job: self.operator.render_job.clone(),
            scene_view: self.scene_view.picture(),
            answers: self.answers.lock().clone(),
            scenes,
            state: self.shown_state(),
        });
    }

    /// The state as control surfaces show it: the selected scene in the colours the active ME keeps.
    fn shown_state(&self) -> Arc<ShowState> {
        let state = self.show.state.shared();
        let Some(id) = state.selected() else { return state };
        let Some((_, palette)) = self.kept_colors(id) else { return state };
        let shown = self.show.controls.controls_in(&palette, id);
        Arc::new((*state).clone().with_controls(id, |_| shown))
    }

    /// Per scene, in the catalog's order: what the show knows about it beside the catalog.
    fn scene_infos(&self, scenes: &[Scene], per_frame: &PerFrame) -> Vec<SceneInfo> {
        let show = &self.show;
        let groups = show.catalog.groups();
        let palette = |scene: &Scene| self.kept_colors(&scene.id).map(|(_, palette)| palette);
        let info = |scene: &Scene| {
            let params = show.controls.param_defs(&scene.id);
            SceneInfo {
                kind: show.sources.loader().kind(&scene.file),
                camera: laterna_algo_camera::CameraNames::of(params.iter().map(|param| param.name.as_str())).is_some(),
                params,
                params_known: show.controls.params_known(&scene.id),
                animation_values: show.controls.animation_values(&scene.id, palette(scene).as_deref()),
                hues: show.controls.hues(&scene.id, palette(scene).as_deref()),
                auto_restart: per_frame.auto_restart(scene, &groups),
                note: show.sources.note(&scene.id),
                cost: show.costs.get(&scene.id),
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
                bank: BankId(self.show.state.bank(&me.name) as u8),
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
            displays: self.operator.displays.clone(),
            frame_rate: self.clock.frame_rate(),
            show_mes: self.show_mes.clone(),
            setup: routing.wizard.map(|_| routing.setup.view()),
        }
    }
}
