//! How an ME is doing: crashes of its own code (a frame that panics is lost, the ME goes on; MAX_CRASHES in a row
//! stop it), scenes that crashed or hang, frames dropped and why (`drop_cause`), the time of each stage of a frame
//! (CPU, and GPU where the driver can measure it), summed up per second.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, Drops, Stage, TimeWindowStats, Times};
use laterna_base_gl::{Gl, OffscreenGlContext};

use crate::render::gpu_timer::GpuTimers;
use crate::source::SourceThread;
use crate::timing::{Lap, Stats};
use super::me::Me;

/// the stages whose GPU time an ME measures
const GPU_STAGES: [Stage; 3] = [Stage::Compose, Stage::Outputs, Stage::Multiview];

/// How long the view shows a crash of the ME's own code.
const CRASH_SHOWN: Duration = Duration::from_secs(60);

pub struct Health {
    /// a crash in this ME's own frame or commands: what and when (shown for CRASH_SHOWN)
    crashed: Option<(String, Instant)>,
    /// frames in a row that crashed
    crashes: u32,
    /// crashed scenes already noted (`SourceRegistry`)
    noted: Vec<String>,
    /// the scenes whose frame is stuck (logged)
    stuck: Vec<String>,
    drops: Drops,
    /// since the last second: frames the ME itself missed, and those of scenes on air (with the last one's source)
    skipped: u32,
    missed: u32,
    missed_by: Option<Arc<SourceThread>>,
    /// the sources on air and how many frames each had missed by now
    on_air: Vec<(*const SourceThread, u64)>,
    /// this frame's stages so far, the clock that marks them, the per-second sums
    times: Times,
    lap: Lap,
    stats: Stats,
    /// GPU time of the mix, the outputs and the multiview copy (None: not measurable here)
    gpu: Option<GpuTimers>,
}

impl Health {
    pub fn new(gl: &OffscreenGlContext) -> Health {
        Health {
            crashed: None,
            crashes: 0,
            noted: vec![],
            stuck: vec![],
            drops: Default::default(),
            skipped: 0,
            missed: 0,
            missed_by: None,
            on_air: vec![],
            times: Times::default(),
            lap: Lap::default(),
            stats: Stats::default(),
            gpu: GpuTimers::new(gl, GPU_STAGES.len()),
        }
    }

    /// Frames in a row that crashed.
    pub fn crashes(&self) -> u32 {
        self.crashes
    }

    /// A frame went through: the crashes in a row are over.
    pub fn frame_ok(&mut self) {
        self.crashes = 0;
    }

    /// A frame crashed.
    pub fn frame_crashed(&mut self) {
        self.crashes += 1;
    }

    /// Pictures that did not come, over the last minute.
    pub fn drops(&self) -> &Drops {
        &self.drops
    }

    /// How far the ME got (for a watchdog).
    pub fn progress(&self) -> Arc<AtomicU64> {
        self.lap.last()
    }

    pub fn begin_frame(&mut self) {
        self.times = Times::default();
    }

    /// The stage `s` ends now.
    pub fn mark(&mut self, s: Stage) {
        self.lap.mark(&mut self.times, s);
    }

    /// This frame came `missed` frames late (`late`: it counts).
    pub fn late(&mut self, late: bool, missed: u32) {
        if late {
            self.skipped += missed;
        }
    }

    /// The frame's times into the second's sums; the second's statistics once it is over.
    pub fn end_frame(&mut self, interval: Duration, late: bool) -> Option<TimeWindowStats> {
        self.stats.end_frame(&self.times, interval, late)
    }

    /// The second is over: its drops with their cause.
    pub fn end_second(&mut self, cause: impl FnOnce(&Health) -> String) {
        let n = std::mem::take(&mut self.skipped) + std::mem::take(&mut self.missed);
        let cause = if n > 0 { cause(self) } else { String::new() };
        self.drops.add(Instant::now(), n, cause);
        self.missed_by = None;
    }

    /// Counts the frames that sources on air did not get to since the ME's last frame.
    pub fn count_missed<'a>(&mut self, on_air: impl Iterator<Item = &'a Arc<SourceThread>>) {
        let mut now: Vec<(*const SourceThread, u64)> = vec![];
        for s in on_air {
            let (p, n) = (Arc::as_ptr(s), s.missed());
            if now.iter().any(|(q, _)| *q == p) {
                continue;
            }
            // one that just went on air starts counting here
            let new = self.on_air.iter().find(|(q, _)| *q == p).map_or(0, |(_, m)| n.saturating_sub(*m));
            if new > 0 {
                self.missed += new as u32;
                self.missed_by = Some(s.clone());
            }
            now.push((p, n));
        }
        self.on_air = now;
    }

    /// The GPU times of an earlier frame, when the timer has them.
    pub fn poll_gpu(&mut self, g: &Gl) {
        if let Some(t) = self.gpu.as_mut() {
            let mut out = [None; GPU_STAGES.len()];
            t.poll(g, &mut out);
            for (s, t) in GPU_STAGES.iter().zip(out) {
                if let Some(t) = t {
                    self.stats.add_gpu(*s, t);
                }
            }
        }
    }

    pub fn gpu_begin(&mut self, stage: usize) {
        if let Some(t) = self.gpu.as_mut() {
            t.begin(stage);
        }
    }

    pub fn gpu_end(&mut self, stage: usize) {
        if let Some(t) = self.gpu.as_mut() {
            t.end(stage);
        }
    }

    /// The ME's own code crashed with `e`.
    pub fn crashed(&mut self, e: String) {
        self.crashed = Some((e, Instant::now()));
    }

    /// The crash of the ME's own code, while it is shown.
    fn own_crash(&mut self) -> Option<String> {
        self.crashed.take_if(|(_, t)| t.elapsed() > CRASH_SHOWN);
        self.crashed.as_ref().map(|(e, _)| format!("the ME itself {}", e))
    }

    pub fn delete(&mut self) {
        if let Some(t) = self.gpu.as_mut() {
            t.delete();
        }
    }
}

/// Where a second's drops came from, as far as it is known. `pace`: the time a frame has; `missed_by`: the last source
/// on air that missed a frame; `on_air`: the sources on air; `work`: the ME's own busiest frame (without waiting);
/// `swap_worst`: the longest swap; `window`: there is an output window.
pub fn drop_cause(pace: Duration, missed_by: Option<(&str, Option<Cost>)>, on_air: &[(&str, Option<Cost>)], w: &TimeWindowStats, work: Duration, swap_worst: Duration, window: bool) -> String {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    // a scene on air that alone fills the GPU
    let gpu = missed_by.iter().chain(on_air).filter_map(|(n, c)| c.and_then(|c| c.gpu.filter(|g| *g > c.mean)).map(|g| (n, g)));
    if let Some((n, g)) = gpu.into_iter().find(|(_, g)| *g > pace.mul_f64(0.8)) {
        return format!("{} needs {:.0} ms of GPU, a frame has {:.0}", n, ms(g), ms(pace));
    }
    if let Some((n, c)) = missed_by {
        return match c {
            Some(c) if c.max > pace && c.waits() => format!("{} took up to {:.0} ms, a frame has {:.0}; it computes {:.1} ms, the rest is waiting for the graphics driver", n, ms(c.max), ms(pace), ms(c.cpu)),
            Some(c) if c.max > pace => format!("{} took up to {:.0} ms, a frame has {:.0}", n, ms(c.max), ms(pace)),
            _ => format!("{} was not done in time", n),
        };
    }
    if work > pace {
        let most = Stage::ALL.into_iter().filter(|s| !s.idle()).max_by_key(|s| w.worst.get(*s)).unwrap();
        return format!("the mixer took {:.0} ms ({}), a frame has {:.0}", ms(work), most.name(), ms(pace));
    }
    if swap_worst > Duration::from_millis(4) {
        return format!("not the scene or the mixer: handing a frame to the display took up to {:.0} ms", ms(swap_worst));
    }
    format!("not the scene or the mixer: the GPU, {} or the system", if window { "the display" } else { "an output" })
}

impl Me {
    /// The ME's own code crashed: it goes on with the next frame, `MeView::warnings` has it for a while.
    pub(super) fn crash(&mut self, e: String) {
        if self.health.crashes <= 1 {
            log::warn!("{}: {} (the ME goes on)", self.name, e);
        }
        self.health.crashed(e);
    }

    /// What is wrong now (MeView::warnings); a scene that crashed is noted once (`SourceRegistry`) (its button's dot), one
    /// that hangs or no longer hangs is logged.
    pub(super) fn warnings(&mut self) -> Vec<String> {
        let mut crashed: Vec<(String, String)> = vec![];
        let mut stuck: Vec<String> = vec![];
        for s in self.sources() {
            if let Some(e) = s.error().filter(|_| !crashed.iter().any(|(n, _)| *n == s.name)) {
                crashed.push((s.name.clone(), e));
            }
            if s.stuck() && !stuck.contains(&s.name) {
                stuck.push(s.name.clone());
            }
        }
        for (n, e) in crashed.iter().filter(|(n, _)| !self.health.noted.contains(n)) {
            self.show.sources.set_note(n, Some(e.clone()));
        }
        self.health.noted = crashed.iter().map(|(n, _)| n.clone()).collect();
        for n in stuck.iter().filter(|n| !self.health.stuck.contains(n)) {
            log::warn!("{}: {}: hangs (a frame takes more than 3 s; its last frame stays, cue it again for a new copy)", self.name, n);
        }
        for n in self.health.stuck.iter().filter(|n| !stuck.contains(n)) {
            log::info!("{}: {}: no longer hangs", self.name, n);
        }
        self.health.stuck = stuck;
        let mut v = self.outputs.warnings();
        v.extend(crashed.into_iter().map(|(n, e)| format!("{}: {}; its last frame stays, cue it again for a new copy", n, e)));
        v.extend(self.health.stuck.iter().map(|n| format!("{}: hangs; its last frame stays, cue it again for a new copy", n)));
        v.extend(self.health.own_crash());
        v
    }

    /// Where the last second's drops came from (see `drop_cause`).
    pub(super) fn drop_cause(&self, w: &TimeWindowStats) -> impl FnOnce(&Health) -> String {
        let window = self.outputs.window.as_deref();
        let pace = self.pacing.pace(window);
        let on_air: Vec<(String, Option<Cost>)> = self.program.pgm.iter().chain(self.keys.iter().filter(|d| d.state.level() > 0.0).filter_map(|d| d.src.as_ref())).map(|s| (s.name.clone(), s.cost())).collect();
        let work = w.worst.work() - if self.pacing.clocked() { w.worst.get(Stage::Outputs) } else { Duration::ZERO };
        let (swap_worst, has_window, w) = (self.pacing.swap_worst(), window.is_some(), *w);
        move |h: &Health| {
            let missed_by = h.missed_by.as_ref().map(|s| (s.name.clone(), s.cost()));
            let on_air: Vec<(&str, Option<Cost>)> = on_air.iter().map(|(n, c)| (n.as_str(), *c)).collect();
            drop_cause(pace, missed_by.as_ref().map(|(n, c)| (n.as_str(), *c)), &on_air, &w, work, swap_worst, has_window)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn cost(mean: u64, max: u64, gpu: Option<u64>) -> Option<Cost> {
        Some(Cost { mean: ms(mean), max: ms(max), gpu: gpu.map(ms), ..Default::default() })
    }

    #[test]
    fn drops_have_a_cause() {
        let w = TimeWindowStats::default();
        assert!(drop_cause(ms(20), None, &[("bg", cost(5, 6, Some(18)))], &w, ms(0), ms(0), true).starts_with("bg needs 18 ms of GPU"));
        assert!(drop_cause(ms(20), Some(("lt", cost(5, 30, None))), &[], &w, ms(0), ms(0), true).starts_with("lt took up to 30 ms"));
        assert!(drop_cause(ms(20), Some(("lt", None)), &[], &w, ms(0), ms(0), true).contains("not done in time"));
        assert!(drop_cause(ms(20), None, &[], &w, ms(25), ms(0), true).starts_with("the mixer took 25 ms"));
        assert!(drop_cause(ms(20), None, &[], &w, ms(0), ms(9), true).contains("handing a frame to the display took up to 9 ms"));
        assert!(drop_cause(ms(20), None, &[], &w, ms(0), ms(0), false).ends_with("the GPU, an output or the system"));
    }
}
