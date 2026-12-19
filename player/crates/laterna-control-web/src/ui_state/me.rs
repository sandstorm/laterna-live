//! An ME as Operate shows it: program and preview, the transition, its key layers, its failed outputs, and how well
//! it plays (`health.rs`).

use std::time::Duration;

use laterna_algo_frametime::Cost;
use laterna_core::api::snapshot::{MeSnapshot, MeView, Snapshot};
use laterna_core::show::route::Route;
use serde::Serialize;
use ts_rs::TS;

use super::health::{health, timing, Health, Timing};
use super::ms;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub name: String,
    pub size: (i32, i32),
    pub pgm: Option<OnProgram>,
    pub pvw: Option<OnPreview>,
    /// an AUTO running: how far (0..1); null: none
    pub mix: Option<f64>,
    /// AUTO's duration in seconds
    pub rate: f64,
    pub ftb: f64,
    pub ftb_on: bool,
    /// 0..1
    pub brightness: f64,
    /// beats between automix takes; 0: off
    pub automix: u16,
    /// the bank control surfaces show
    pub bank: usize,
    pub fps: f64,
    /// the ME stopped: why
    pub error: Option<String>,
    /// what is wrong while it goes on
    pub warnings: Vec<String>,
    /// scenes loading
    pub loading: Vec<String>,
    pub down: Vec<DownOutput>,
    /// seconds until the failed outputs are tried again
    pub retry_in: u64,
    /// the display refreshes at this rate, which does not fit the ME's
    pub wrong_hz: Option<f64>,
    pub target_fps: f64,
    pub gpu_parts: GpuParts,
    pub health: Health,
    /// the last second's frames (null: none yet)
    pub timing: Option<Timing>,
    pub keys: Vec<KeyLayer>,
}

#[derive(Serialize, TS)]
pub struct OnProgram {
    pub name: String,
    /// its frame's render time
    pub ms: f64,
}

#[derive(Serialize, TS)]
pub struct OnPreview {
    pub name: String,
    pub ms: f64,
    /// held at its first frame until taken
    pub held: bool,
}

#[derive(Serialize, TS)]
pub struct KeyLayer {
    pub src: Option<String>,
    pub on: bool,
    /// 0..1 now
    pub level: f64,
    /// armed: goes on air with the next take
    pub tie: bool,
    pub rate: f64,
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
    pub fn of(m: &MeSnapshot, s: &Snapshot) -> Me {
        let v = &m.view;
        let cost_of = |id: &str| s.scene(id).and_then(|(_, i)| i.cost);
        let on_air = v.pgm.as_ref().and_then(|p| cost_of(&p.0)).filter(|(_, live)| *live).map(|(c, _)| c);
        let cap = v.pgm.as_ref().map_or(0.0, |p| s.per_frame.cap(&p.0).fps);
        Me {
            name: m.name.clone(),
            size: m.size,
            pgm: v.pgm.as_ref().map(|p| OnProgram { name: p.0.clone(), ms: ms(p.1) }),
            pvw: v.pvw.as_ref().map(|p| OnPreview { name: p.0.clone(), ms: ms(p.1), held: p.2 }),
            mix: v.mix,
            rate: v.rate,
            ftb: v.ftb,
            ftb_on: v.ftb_on,
            brightness: v.brightness,
            automix: v.automix,
            bank: m.bank,
            fps: v.fps,
            error: v.error.clone(),
            warnings: v.warnings.clone(),
            loading: v.loading.clone(),
            down: down(v),
            retry_in: v.retry_in,
            wrong_hz: v.wrong_hz,
            target_fps: v.target_fps.fps(),
            gpu_parts: gpu_parts(v, &cost_of),
            health: health(v, on_air, cap, gpu_load(s)),
            timing: v.timing.as_ref().map(|w| timing(w, v.target_fps)),
            keys: v.keys.iter().map(|k| KeyLayer { src: k.src.clone(), on: k.on, level: k.level, tie: k.tie, rate: k.rate }).collect(),
        }
    }
}

/// The ME's failed outputs.
pub fn down(v: &MeView) -> Vec<DownOutput> {
    v.down.iter().map(|(r, e)| DownOutput { output: r.clone(), error: e.clone() }).collect()
}

/// The GPU's time that everything running takes, per second: the scenes and the MEs' mixers.
fn gpu_load(s: &Snapshot) -> f32 {
    let scenes: f32 = s.info.iter().filter_map(|i| i.cost).filter(|(_, live)| *live).filter_map(|(c, _)| Some(c.gpu?.as_secs_f32() * c.fps)).sum();
    let mixers: f32 = s.mes.iter().filter_map(|m| m.view.timing.as_ref()).map(|w| w.gpu.iter().flatten().sum::<Duration>().as_secs_f32() * w.fps).sum();
    scenes + mixers
}

fn gpu_parts(v: &MeView, cost_of: &dyn Fn(&str) -> Option<(Cost, bool)>) -> GpuParts {
    let mut air: Vec<&str> = v.pgm.iter().map(|p| p.0.as_str()).chain(v.keys.iter().filter(|k| k.level > 0.0).filter_map(|k| k.src.as_deref())).collect();
    air.sort();
    air.dedup();
    let of = |id: &str| cost_of(id).filter(|(_, live)| *live).map_or(0.0, |(c, _)| c.gpu.unwrap_or_default().as_secs_f32() * c.fps);
    let pvw = v.pvw.as_ref().map(|p| p.0.as_str()).filter(|p| !air.contains(p));
    GpuParts { air: air.iter().map(|id| of(id)).sum(), preview: pvw.map_or(0.0, of) }
}

