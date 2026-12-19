//! How well an ME plays: dropped frames, the room the scene on air leaves (`Health`), and the last second's frame
//! timing per stage (`Timing`).

use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, Rate, Stage, TimeWindowStats};
use laterna_core::api::snapshot::MeView;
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
    pub uneven_hz: Option<f64>,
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
pub(super) fn health(v: &MeView, cost: Option<Cost>, cap: f32, gpu: f32) -> Health {
    let now = Instant::now();
    let last = v.drops.last(now);
    let load = cost.and_then(|c| v.load(&c, cap, gpu).map(|l| (l, if c.mean.is_zero() { 0.0 } else { l.patch * c.cpu.div_duration_f32(c.mean) })));
    Health {
        dropped: v.drops.last_minute(now),
        recent: v.drops.recent(now),
        last_drop: last.map(|d| d.as_secs_f64()),
        cause: last.map(|_| v.drops.cause().to_string()),
        smooth: last.is_none_or(|d| d > Duration::from_secs(10)) && v.uneven_hz.is_none() && v.error.is_none(),
        uneven_hz: v.uneven_hz,
        pace_ms: ms(v.pace),
        headroom: load.map(|(l, _)| l.headroom().0),
        limit: load.map(|(l, _)| l.headroom().1.to_string()),
        load: load.map(|(l, work)| Load { patch: l.patch, patch_work: work, mixer: l.mixer, gpu: l.gpu }),
    }
}

pub(super) fn timing(w: &TimeWindowStats, target: Rate) -> Timing {
    let stages = Stage::ALL.iter().map(|s| StageTiming { name: s.name().to_string(), idle: s.idle(), mean: ms(w.mean.get(*s)), worst: ms(w.worst.get(*s)), gpu: w.gpu[*s as usize].map(ms) }).collect();
    Timing {
        fps: w.fps,
        late: w.late,
        worst_ms: ms(w.longest),
        period_ms: 1000.0 / target.fps(),
        work: ms(w.mean.work()),
        worst_work: ms(w.worst.work()),
        gpu: w.gpu.iter().flatten().copied().reduce(|a, b| a + b).map(ms),
        stages,
    }
}
