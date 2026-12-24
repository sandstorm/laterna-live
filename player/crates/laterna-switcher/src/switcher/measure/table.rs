//! The measuring run's table: a row per patch, the worst first.

use std::fmt::Write;
use std::time::Duration;

use laterna_algo_frametime::{Cost, Load};
use laterna_core::show::ids::SceneId;

/// A second of a patch on air.
pub(super) struct Sample {
    pub(super) fps: f32,
    pub(super) dropped: u64,
    pub(super) cost: Cost,
    pub(super) load: Load,
}

/// A patch measured.
pub(super) struct Row {
    pub(super) id: SceneId,
    /// the seconds measured, or why not
    pub(super) result: Result<Vec<Sample>, String>,
    /// why frames were dropped, as the ME says
    pub(super) cause: String,
    /// measured again: the frames dropped a second the first time
    pub(super) first: Option<f32>,
}

/// The table. `about`: the conditions, for its first line; `patches`: how many were to be measured, `each`: seconds.
pub(super) fn report(rows: &[Row], about: &str, patches: usize, each: u64) -> String {
    let mut sorted: Vec<&Row> = rows.iter().collect();
    sorted.sort_by(|a, b| b.badness().total_cmp(&a.badness()));
    let wide = sorted.iter().map(|r| r.id.as_str().chars().count()).max().unwrap_or(0).max(5);
    let mut table = format!("{}\n{} of {} patches measured, {} s each, the worst first\n", about, rows.len(), patches, each);
    table.push_str("smooth: no frame dropped (a dropped frame: the picture before it stays on for one more)\n\n");
    let _ = writeln!(table, "{:wide$}  smooth  dropped/s  frames/s  headroom  limit    ms/frame   max  computing  waiting   GPU  mixer GPU", "patch");
    for row in sorted {
        table.push_str(&row.line(wide));
        if let Some(first) = row.first {
            let verdict = if row.dropped() > 0.0 { "" } else { ": something else was in its way" };
            let _ = writeln!(table, "{:wide$}    measured twice; {:.1} dropped/s the first time{}", "", first, verdict);
        }
        if !row.cause.is_empty() {
            let _ = writeln!(table, "{:wide$}    {}", "", row.cause.replace(&format!("{} ", row.id), ""));
        }
    }
    table
}

fn mean(samples: &[Sample], f: impl Fn(&Sample) -> f32) -> f32 {
    samples.iter().map(f).sum::<f32>() / samples.len().max(1) as f32
}

/// Milliseconds, for the table.
fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

impl Row {
    /// Frames dropped a second, on average.
    pub(super) fn dropped(&self) -> f32 {
        self.result.as_ref().map_or(0.0, |samples| mean(samples, |s| s.dropped as f32))
    }

    /// Failed first, then by dropped frames, then by how full it is.
    fn badness(&self) -> f32 {
        match &self.result {
            Err(_) => f32::MAX,
            Ok(samples) => mean(samples, |s| s.dropped as f32) * 1000.0 + mean(samples, |s| 1.0 - s.load.headroom().0),
        }
    }

    /// The row as a line of the table, `wide` the width of the patch column.
    pub(super) fn line(&self, wide: usize) -> String {
        let samples = match &self.result {
            Err(e) => return format!("{:wide$}  FAILED: {}\n", self.id, e),
            Ok(samples) => samples,
        };
        let (took, cpu) = (mean(samples, |s| ms(s.cost.mean)), mean(samples, |s| ms(s.cost.cpu)));
        let dropped = mean(samples, |s| s.dropped as f32);
        let (room, limit) = mean_load(samples).headroom();
        let limit = if limit == "patch" && cpu < 0.5 * took { "waiting" } else { limit };
        format!(
            "{:wide$}  {:<6}  {:>9.1}  {:>8.1}  {:>6.0} %  {:<9}{:>7.1}  {:>5.1}  {:>9.1}  {:>7.1}  {:>4}  {:>9}\n",
            self.id,
            if dropped > 0.0 { "NO" } else { "yes" },
            dropped,
            mean(samples, |s| s.fps),
            room * 100.0,
            limit,
            took,
            samples.iter().map(|s| ms(s.cost.max)).fold(0.0, f32::max),
            cpu,
            (took - cpu).max(0.0),
            gpu_ms(samples),
            mixer_gpu_ms(samples)
        )
    }
}

fn mean_load(samples: &[Sample]) -> Load {
    let gpu = samples[0].load.gpu.map(|_| mean(samples, |s| s.load.gpu.unwrap_or(0.0)));
    Load { patch: mean(samples, |s| s.load.patch), mixer: mean(samples, |s| s.load.mixer), gpu }
}

/// The patch's GPU time a frame ("–": not measured).
fn gpu_ms(samples: &[Sample]) -> String {
    samples[0].cost.gpu.map_or("–".into(), |_| format!("{:.1}", mean(samples, |s| ms(s.cost.gpu.unwrap_or_default()))))
}

/// The rest of the GPU's time a frame: the mixes and the multiview ("–": not measured).
fn mixer_gpu_ms(samples: &[Sample]) -> String {
    let rest = |s: &Sample| (s.load.gpu.unwrap_or(0.0) * 1000.0 / s.cost.fps.max(1.0) - ms(s.cost.gpu.unwrap_or_default())).max(0.0);
    samples[0].load.gpu.map_or("–".into(), |_| format!("{:.1}", mean(samples, rest)))
}
