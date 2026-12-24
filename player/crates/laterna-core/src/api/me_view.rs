//! What an ME does, as one value (`MeView`): its thread builds it whole every frame and swaps it in; the snapshot
//! carries the latest of every ME.

use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, Drops, FrameRate, Load, Stage, TimeWindowStats};
use serde::{Serialize, Serializer};

use crate::api::command::DskCommand;
use laterna_show_types::ids::{DskId, SceneId};
use crate::show::automix::Automix;
use crate::show::brightness::Brightness;
use crate::show::route::Route;
use crate::show::settings::TransitionRate;
use crate::show::state::OnAir;

#[derive(Clone, Default, Debug)]
pub struct MeView {
    pub program: Option<OnProgram>,
    pub preview: Option<OnPreview>,
    /// an AUTO running, or the transition bar moved: how far, 0..1
    pub transition_position: Option<f64>,
    /// where the transition bar rests: the next transition moves it to the other end
    pub bar_rest: crate::show::transition_bar::BarPosition,
    /// how long an AUTO takes
    pub transition_rate: TransitionRate,
    pub fade_to_black: FadeToBlack,
    pub brightness: Brightness,
    /// the ME runs itself (None: off)
    pub automix: Option<Automix>,
    /// the last second's frame timing
    pub timing: Option<TimeWindowStats>,
    /// the frame rate the ME aims at
    pub frame_rate: FrameRate,
    /// frames a second, measured over the last second
    pub measured_fps: f64,
    /// the output window's display refreshes at a rate that does not fit the frame rate (None: it fits, or no window)
    pub display_fit: Option<DisplayFit>,
    /// when a save in the editor last reloaded the scene on preview (the multiview shows RELOADED for a while)
    pub reloaded: Option<Instant>,
    /// scenes loading (in the background)
    pub loading: Vec<SceneId>,
    /// pictures that did not come, over the last minute
    pub drops: Drops,
    /// the time between two frames: the show's, or the display's if the output window sets the pace
    pub pace: Duration,
    /// a DeckLink card sets the pace: the outputs stage mostly waits for it
    pub clocked: bool,
    /// the ME stopped: why
    pub error: Option<String>,
    /// what is wrong now while the ME goes on: crashed scenes it shows, failed outputs, a crash of its own
    pub warnings: Vec<String>,
    /// its failed outputs and why
    pub down: Vec<(Route, String)>,
    /// the sizes of its open outputs that have one (a card's mode, a window), in pixels
    pub sizes: Vec<(Route, (i32, i32))>,
    /// when they are tried again
    pub retry_in: RetryIn,
    pub dsks: Vec<DskView>,
}

impl MeView {
    /// DSK `dsk` (None: the ME has fewer).
    pub fn dsk(&self, dsk: DskId) -> Option<&DskView> {
        self.dsks.get(dsk.index())
    }

    /// What is on program and preview, once nothing is loading (None: not settled, or both black).
    pub fn on_air(&self) -> Option<OnAir> {
        let on_air = OnAir { program: self.program.as_ref().map(|p| p.scene.clone()), preview: self.preview.as_ref().map(|p| p.scene.clone()) };
        (self.loading.is_empty() && on_air != OnAir::default()).then_some(on_air)
    }

    /// Whether `scene` can be seen on this ME's outputs: on program, coming there with a transition, or on a DSK.
    pub fn shows(&self, scene: &SceneId) -> bool {
        let program = self.program.as_ref().is_some_and(|program| program.scene == *scene);
        let coming = self.transition_position.is_some() && self.preview.as_ref().is_some_and(|preview| preview.scene == *scene);
        program || coming || self.dsks.iter().any(|dsk| dsk.shows() && dsk.source.as_ref() == Some(scene))
    }

    /// What the scene on air and this ME use of a frame (None: not measured yet). `cost`: the scene's; `cap`: its
    /// frame rate cap (0: none); `gpu`: the part of the GPU's time that everything running takes.
    pub fn load(&self, cost: &Cost, cap: f32, gpu: f32) -> Option<Load> {
        let w = self.timing.as_ref().filter(|_| !self.pace.is_zero())?;
        let pace = self.pace;
        // a DeckLink card's queue is waited for in the outputs stage
        let work = w.mean.work() - if self.clocked { w.mean.get(Stage::Outputs) } else { Duration::ZERO };
        let per_render = if cap > 0.0 { pace.max(Duration::from_secs_f32(1.0 / cap)) } else { pace };
        Some(Load { patch: cost.mean.div_duration_f32(per_render), mixer: work.div_duration_f32(pace), gpu: cost.gpu.map(|_| gpu) })
    }
}

/// The scene on program.
#[derive(Clone, PartialEq, Debug)]
pub struct OnProgram {
    pub scene: SceneId,
    /// how long its frame took to render
    pub render_time: Duration,
}

/// The scene on preview.
#[derive(Clone, PartialEq, Debug)]
pub struct OnPreview {
    pub scene: SceneId,
    pub render_time: Duration,
    /// it waits at its first frame until taken (restart on take)
    pub held: bool,
}

/// The ME's fade to black.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct FadeToBlack {
    /// how black now, 0..1
    pub level: f64,
    /// going (or gone) to black
    pub on: bool,
    pub rate: TransitionRate,
}

/// The output window's display, whose refresh rate does not fit the ME's frame rate.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DisplayFit {
    /// the display's refresh rate
    pub hz: f64,
    pub fit: Fit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Fit {
    /// the window sets the pace: frames come evenly, at the display's rate instead of the ME's
    Wrong,
    /// the ME sets the pace: the display shows some frames longer than others
    Uneven,
}

/// When failed outputs are tried again. As JSON: "now" (trying), or {"after": seconds}.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum RetryIn {
    #[default]
    Now,
    #[serde(serialize_with = "whole_seconds")]
    After(#[cfg_attr(feature = "ts", ts(type = "number"))] Duration),
}

/// A duration as JSON: whole seconds, rounded up.
fn whole_seconds<S: Serializer>(duration: &Duration, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_u64(duration.as_secs_f64().ceil() as u64)
}

/// What a DSK (downstream key) does.
#[derive(Clone, Default, Debug)]
pub struct DskView {
    /// its scene
    pub source: Option<SceneId>,
    /// on air (or fading on)
    pub on_air: bool,
    /// 0..1 now
    pub level: f64,
    /// armed: goes on or off air with the next take
    pub tie: bool,
    pub rate: TransitionRate,
}

impl DskView {
    /// Its button for `scene` pressed: armed with it, or disarmed when it is armed with it already.
    pub fn arm(&self, scene: SceneId) -> DskCommand {
        let armed = !(self.tie && self.source.as_ref() == Some(&scene));
        DskCommand::Arm { scene, armed }
    }

    /// CUT pressed: off air when it is on, else on.
    pub fn cut(&self) -> DskCommand {
        DskCommand::Cut { on_air: !self.on_air }
    }

    /// AUTO pressed: fades off when it is on, else on.
    pub fn auto(&self) -> DskCommand {
        DskCommand::Auto { on_air: !self.on_air }
    }

    /// It shows (on air, or fading).
    pub fn shows(&self) -> bool {
        self.on_air || self.level > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_algo_frametime::{Times, STAGES};

    #[test]
    fn what_can_be_seen() {
        let preview = Some(OnPreview { scene: "g/a".into(), render_time: Duration::ZERO, held: false });
        let view = MeView { preview, ..Default::default() };
        assert!(!view.shows(&"g/a".into()), "only on preview");
        assert!(MeView { transition_position: Some(0.0), ..view }.shows(&"g/a".into()), "an AUTO running");
        let program = Some(OnProgram { scene: "g/a".into(), render_time: Duration::ZERO });
        assert!(MeView { program, ..Default::default() }.shows(&"g/a".into()));
        let dsk = |on_air| MeView { dsks: vec![DskView { source: Some("g/a".into()), on_air, ..Default::default() }], ..Default::default() };
        assert_eq!([dsk(true).shows(&"g/a".into()), dsk(false).shows(&"g/a".into())], [true, false]);
    }

    #[test]
    fn load_of_the_scene_on_air() {
        let ms = Duration::from_millis;
        let w = TimeWindowStats { fps: 50.0, mean: Times([ms(1); STAGES]), ..Default::default() };
        let v = MeView { pace: ms(20), timing: Some(w), ..Default::default() };
        let cost = Cost { mean: ms(5), gpu: Some(ms(1)), ..Default::default() };
        let l = v.load(&cost, 0.0, 0.5).unwrap();
        assert!((l.patch - 0.25).abs() < 1e-6 && (l.mixer - 0.3).abs() < 1e-6 && l.gpu == Some(0.5), "{:?}", l);
        assert!((v.load(&cost, 10.0, 0.5).unwrap().patch - 0.05).abs() < 1e-6, "capped: 100 ms per render");
        assert!(MeView::default().load(&cost, 0.0, 0.5).is_none(), "not measured yet");
    }
}
