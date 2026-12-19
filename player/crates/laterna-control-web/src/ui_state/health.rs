//! How well an ME plays: dropped frames, the room the scene on air leaves (`Health`), and the last second's frame
//! timing per stage (`Timing`).

use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, FrameRate, Stage, TimeWindowStats};
use laterna_core::api::me_view::{Fit, MeView};
use serde::Serialize;
use ts_rs::TS;

use super::ms;

/// The operator's three questions: are frames dropped (how many in the last minute, why), does it play smoothly, and
/// how much room does the scene on air leave (0..1, and what limits it).
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    /// dropped frames in the last minute
    pub dropped: u32,
    /// dropped frames per second, the last 60 seconds
    pub recent: Vec<u32>,
    /// seconds since the last drop
    pub last_drop: Option<f64>,
    pub cause: Option<String>,
    pub smooth: bool,
    pub pace_ms: f64,
    /// what a frame's time leaves (0..1)
    pub headroom: Option<f32>,
    /// what limits it: "GPU", "patch", "mixer CPU"
    pub limit: Option<String>,
    pub load: Option<Load>,
}

/// Parts of a frame's time, 0..1.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    /// the scene on air
    pub patch: f32,
    /// of that, what its thread computed
    pub patch_work: f32,
    pub mixer: f32,
    pub gpu: Option<f32>,
}

/// A second of an ME's frames: fps, late frames, the frame period, ms per stage (mean, and in the busiest frame).
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    pub fps: f32,
    pub late: u32,
    pub worst_ms: f64,
    pub period_ms: f64,
    /// ms of work per frame (waiting left out)
    pub work: f64,
    pub worst_work: f64,
    pub gpu: Option<f64>,
    pub stages: Vec<StageTiming>,
}

#[derive(Serialize, TS)]
pub struct StageTiming {
    pub name: String,
    /// the stage waits (clock, display, pace)
    pub idle: bool,
    pub mean: f64,
    pub worst: f64,
    pub gpu: Option<f64>,
}

/// `cost`, `cap`: the scene on air's; `gpu`: the part of the GPU's time that everything running takes.
pub(super) fn health(view: &MeView, cost: Option<Cost>, cap: f32, gpu: f32) -> Health {
    let now = Instant::now();
    let last = view.drops.last(now);
    // the load, and the part of the patch's that is computing (its thread's CPU time of its frame time)
    let with_work = |cost: Cost, load: laterna_algo_frametime::Load| (load, if cost.mean.is_zero() { 0.0 } else { load.patch * cost.cpu.div_duration_f32(cost.mean) });
    let load = cost.and_then(|cost| view.load(&cost, cap, gpu).map(|load| with_work(cost, load)));
    let uneven = view.display_fit.is_some_and(|display| display.fit == Fit::Uneven);
    Health {
        dropped: view.drops.last_minute(now),
        recent: view.drops.recent(now),
        last_drop: last.map(|ago| ago.as_secs_f64()),
        cause: last.map(|_| view.drops.cause().to_string()),
        smooth: last.is_none_or(|ago| ago > Duration::from_secs(10)) && !uneven && view.error.is_none(),
        pace_ms: ms(view.pace),
        headroom: load.map(|(load, _)| load.headroom().0),
        limit: load.map(|(load, _)| load.headroom().1.to_string()),
        load: load.map(|(load, work)| Load { patch: load.patch, patch_work: work, mixer: load.mixer, gpu: load.gpu }),
    }
}

pub(super) fn timing(window: &TimeWindowStats, target: FrameRate) -> Timing {
    let stage = |stage: &Stage| StageTiming { name: stage.name().to_string(), idle: stage.idle(), mean: ms(window.mean.get(*stage)), worst: ms(window.worst.get(*stage)), gpu: window.gpu[*stage as usize].map(ms) };
    let stages = Stage::ALL.iter().map(stage).collect();
    Timing {
        fps: window.fps,
        late: window.late,
        worst_ms: ms(window.longest),
        period_ms: 1000.0 / target.fps(),
        work: ms(window.mean.work()),
        worst_work: ms(window.worst.work()),
        gpu: window.gpu.iter().flatten().copied().reduce(|a, b| a + b).map(ms),
        stages,
    }
}
