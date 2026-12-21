//! An ME as Operate shows it: program and preview, the transition, its DSKs, its failed outputs, and how well
//! it plays (`health.rs`).

use std::time::Duration;

use laterna_algo_frametime::{Cost, FrameRate};
use laterna_core::api::command::{BankId, SceneId};
use laterna_core::api::me_view::{DisplayFit, FadeToBlack, MeView, RetryIn};
use laterna_core::api::snapshot::{MeSnapshot, Snapshot};
use laterna_core::show::automix::Automix;
use laterna_core::show::brightness::Brightness;
use laterna_core::show::palette::KeepsColors;
use laterna_core::show::config::MeName;
use laterna_core::show::route::{first_window, Route};
use laterna_core::show::settings::{FullScreen, TransitionRate};
use serde::Serialize;
use ts_rs::TS;

use super::health::{Health, Timing, health, timing};
use super::ms;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub name: MeName,
    pub size: (i32, i32),
    pub program: Option<OnProgram>,
    pub preview: Option<OnPreview>,
    /// an AUTO running or the transition bar moved: how far (0..1); null: none
    pub transition_position: Option<f64>,
    /// where the transition bar rests (0 or 1): the next transition moves it to the other end
    pub bar_rest: laterna_core::show::transition_bar::BarPosition,
    /// how long an AUTO takes
    pub transition_rate: TransitionRate,
    pub fade_to_black: FadeToBlack,
    /// 0..1
    pub brightness: Brightness,
    /// the ME runs itself (null: automix off)
    pub automix: Option<Automix>,
    /// every background shows in the colours the ME keeps
    pub keeps_colors: KeepsColors,
    /// the bank control surfaces show
    pub bank: BankId,
    /// its first window is open (false: closed, or it has none)
    pub window_open: bool,
    /// its first window fills a display (also while it is closed)
    pub window_full_screen: FullScreen,
    /// frames a second, measured
    pub measured_fps: f64,
    /// the ME stopped: why
    pub error: Option<String>,
    /// what is wrong while it goes on
    pub warnings: Vec<String>,
    /// scenes loading
    pub loading: Vec<String>,
    pub down: Vec<DownOutput>,
    /// when the failed outputs are tried again
    pub retry_in: RetryIn,
    /// the output display refreshes at a rate that does not fit the ME's (null: it fits)
    pub display_fit: Option<DisplayFit>,
    #[ts(as = "f64")]
    pub frame_rate: FrameRate,
    pub gpu_parts: GpuParts,
    pub health: Health,
    /// the last second's frames (null: none yet)
    pub timing: Option<Timing>,
    pub dsks: Vec<Dsk>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OnProgram {
    pub scene: SceneId,
    /// its frame's render time
    pub render_ms: f64,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OnPreview {
    pub scene: SceneId,
    pub render_ms: f64,
    /// held at its first frame until taken
    pub held: bool,
}

/// A downstream key.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Dsk {
    pub source: Option<SceneId>,
    pub on_air: bool,
    /// 0..1 now
    pub level: f64,
    /// armed: goes on air with the next take
    pub tie: bool,
    pub rate: TransitionRate,
}

/// An output that failed, and why.
#[derive(Serialize, TS)]
pub struct DownOutput {
    pub output: Route,
    pub error: String,
}

/// The GPU's load (1.0: all of it) by the scenes this ME has on air and by the one only on preview.
#[derive(Serialize, TS)]
pub struct GpuParts {
    pub air: f32,
    pub preview: f32,
}

impl Me {
    /// ME `me` of `snapshot` as Operate shows it.
    pub fn of(me: &MeSnapshot, snapshot: &Snapshot) -> Me {
        let view = &me.view;
        let cost_of = |id: &str| snapshot.scene(id).and_then(|(_, info)| info.cost);
        let on_air = view.program.as_ref().and_then(|program| cost_of(program.scene.as_str())).filter(|(_, live)| *live).map(|(cost, _)| cost);
        let cap = view.program.as_ref().map_or(0.0, |program| snapshot.per_frame.cap(program.scene.as_str()).fps);
        Me {
            name: me.name.clone(),
            size: me.size,
            program: view.program.as_ref().map(|program| OnProgram { scene: program.scene.clone(), render_ms: ms(program.render_time) }),
            preview: view.preview.as_ref().map(|preview| OnPreview { scene: preview.scene.clone(), render_ms: ms(preview.render_time), held: preview.held }),
            transition_position: view.transition_position,
            bar_rest: view.bar_rest,
            transition_rate: view.transition_rate,
            fade_to_black: view.fade_to_black,
            brightness: view.brightness,
            automix: view.automix,
            keeps_colors: snapshot.per_frame.keeps_colors(me.name.as_str()),
            bank: me.bank,
            window_open: first_window(&snapshot.outputs.routes, me.name.as_str()).is_some_and(|(route, _)| route.open),
            window_full_screen: first_window(&snapshot.outputs.routes, me.name.as_str()).map_or(FullScreen(false), |(_, window)| window.full_screen),
            measured_fps: view.measured_fps,
            error: view.error.clone(),
            warnings: view.warnings.clone(),
            loading: view.loading.clone(),
            down: down(view),
            retry_in: view.retry_in,
            display_fit: view.display_fit,
            frame_rate: view.frame_rate,
            gpu_parts: gpu_parts(view, &cost_of),
            health: health(view, on_air, cap, gpu_load(snapshot)),
            timing: view.timing.as_ref().map(|window| timing(window, view.frame_rate)),
            dsks: view.dsks.iter().map(|dsk| Dsk { source: dsk.source.clone(), on_air: dsk.on_air, level: dsk.level, tie: dsk.tie, rate: dsk.rate }).collect(),
        }
    }
}

/// The ME's failed outputs.
fn down(view: &MeView) -> Vec<DownOutput> {
    down_outputs(&view.down)
}

pub fn down_outputs(down: &[(Route, String)]) -> Vec<DownOutput> {
    down.iter().map(|(route, error)| DownOutput { output: route.clone(), error: error.clone() }).collect()
}

/// The GPU's time that everything running takes, per second: the scenes and the MEs' mixers.
fn gpu_load(snapshot: &Snapshot) -> f32 {
    let live = snapshot.info.iter().filter_map(|info| info.cost).filter(|(_, live)| *live);
    let scenes: f32 = live.filter_map(|(cost, _)| Some(cost.gpu?.as_secs_f32() * cost.fps)).sum();
    let timings = snapshot.mes.iter().filter_map(|me| me.view.timing.as_ref());
    let mixers: f32 = timings.map(|window| window.gpu.iter().flatten().sum::<Duration>().as_secs_f32() * window.fps).sum();
    scenes + mixers
}

/// The GPU's time per second of what is on air (program and keys that show) and of the preview, if it is another.
fn gpu_parts(view: &MeView, cost_of: &dyn Fn(&str) -> Option<(Cost, bool)>) -> GpuParts {
    let keys = view.dsks.iter().filter(|dsk| dsk.level > 0.0).filter_map(|dsk| dsk.source.as_ref().map(SceneId::as_str));
    let mut air: Vec<&str> = view.program.iter().map(|program| program.scene.as_str()).chain(keys).collect();
    air.sort();
    air.dedup();
    let of = |id: &str| cost_of(id).filter(|(_, live)| *live).map_or(0.0, |(cost, _)| cost.gpu.unwrap_or_default().as_secs_f32() * cost.fps);
    let preview = view.preview.as_ref().map(|preview| preview.scene.as_str()).filter(|id| !air.contains(id));
    GpuParts { air: air.iter().map(|id| of(id)).sum(), preview: preview.map_or(0.0, of) }
}

