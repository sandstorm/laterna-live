//! What the ME does, published whole once a frame (`MeView`).

use std::sync::Arc;
use std::time::Instant;

use laterna_core::api::command::SceneId;
use laterna_core::api::snapshot::{DskView, MeView};

use super::me::Me;

impl Me {
    pub(super) fn publish_view(&mut self) {
        let warnings = self.warnings();
        let now = Instant::now();
        let window = self.outputs.window.as_deref();
        let t = &self.program.transition;
        let (timing, drops) = self.last_second.clone();
        self.views.store(Arc::new(MeView {
            pgm: self.program.pgm.as_ref().map(|s| (s.name.clone(), s.took())),
            pvw: self.program.pvw.as_ref().map(|s| (s.name.clone(), s.took(), s.held())),
            loading: self.program.loading.iter().map(|(s, _)| s.name.clone()).collect(),
            mix: t.mix(now),
            rate: t.rate(),
            ftb: t.ftb(),
            ftb_on: t.ftb_on(),
            brightness: self.brightness,
            automix: self.automix.as_ref().map_or(0, |m| m.every()),
            timing,
            measured_fps: self.pacing.fps(),
            frame_rate: self.pacing.target_fps(),
            wrong_hz: self.pacing.wrong_hz(window),
            reloaded: self.program.reloaded_at,
            drops,
            pace: self.pacing.pace(window),
            clocked: self.pacing.clocked(),
            uneven_hz: self.pacing.uneven_hz(window),
            error: None,
            warnings,
            down: self.outputs.down.iter().map(|(r, e)| (r.clone(), e.to_string())).collect(),
            retry_in: self.outputs.reopen.seconds(),
            dsks: self.dsks.iter().map(|d| DskView { source: d.src.as_ref().map(|s| SceneId(s.name.clone())), on_air: d.state.on(), level: d.state.level(), tie: d.state.tie(), rate: d.state.rate() }).collect(),
        }));
    }
}
