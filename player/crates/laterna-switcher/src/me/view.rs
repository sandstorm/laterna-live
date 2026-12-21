//! What the ME does, published whole once a frame (`MeView`).

use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::SceneId;
use laterna_core::api::me_view::{DskView, FadeToBlack, MeView, OnPreview, OnProgram};

use super::health::LastSecond;
use super::me::Me;

impl Me {
    pub(super) fn publish_view(&mut self) {
        let warnings = self.warnings();
        let now = Instant::now();
        let window = self.outputs.windows().pacing().map(|window| &**window);
        let t = &self.program.transition;
        let LastSecond { timing, drops } = self.health.last_second().clone();
        self.views.store(Arc::new(MeView {
            program: self.program.pgm.as_ref().map(|s| OnProgram { scene: SceneId(s.name.clone()), render_time: s.took() }),
            preview: self.program.pvw.as_ref().map(|s| OnPreview { scene: SceneId(s.name.clone()), render_time: s.took(), held: s.held() }),
            loading: self.program.loading.iter().map(|(s, _)| s.name.clone()).collect(),
            transition_position: t.mix(now),
            bar_rest: t.bar_rest(),
            transition_rate: t.rate(),
            fade_to_black: FadeToBlack { level: t.ftb(), on: t.ftb_on(), rate: t.rate() },
            brightness: self.brightness,
            automix: self.automix.settings(),
            timing,
            measured_fps: self.pacing.measured_fps(),
            frame_rate: self.pacing.frame_rate(),
            display_fit: self.pacing.display_fit(window),
            reloaded: self.program.reloaded_at,
            drops,
            pace: self.pacing.pace(window),
            clocked: self.pacing.clocked(),
            error: None,
            warnings,
            down: self.outputs.down(),
            sizes: self.outputs.shown_sizes(),
            retry_in: self.outputs.retry_in(),
            dsks: self.dsks.iter().map(|d| DskView { source: d.src.as_ref().map(|s| SceneId(s.name.clone())), on_air: d.state.on(), level: d.state.level(), tie: d.state.tie(), rate: d.state.rate() }).collect(),
        }));
    }
}
