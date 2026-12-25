//! `Health`: how an ME is doing: crashes of its own code (a frame that panics is lost, the ME goes on; MAX_CRASHES in
//! a row stop it), frames dropped (their cause: `drop_cause`), the time of each stage of a frame (CPU, and GPU where
//! the driver can measure it), summed up per second. What is wrong now, for the view: `warnings`.

use laterna_show_types::ids::SceneId;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};

use laterna_algo_frametime::{Drops, Stage, TimeWindowStats, Times};
use laterna_base_gl::{Gl, OffscreenGlContext};

use crate::render::gpu_timer::GpuTimers;
use crate::source::SourceThread;
use crate::timing::{Lap, Stats};

/// the stages whose GPU time an ME measures
const GPU_STAGES: [Stage; 3] = [Stage::Compose, Stage::Outputs, Stage::Multiview];

/// How long the view shows a crash of the ME's own code.
const CRASH_SHOWN: Duration = Duration::from_secs(60);

pub struct Health {
    /// a crash in this ME's own frame or commands: what and when (shown for CRASH_SHOWN)
    crashed: Option<(String, Instant)>,
    /// frames in a row that crashed
    crashes: u32,
    /// the scenes that crashed, and why (noted: `SourceRegistry`)
    pub(super) crashed_scenes: Vec<(SceneId, String)>,
    /// the scenes whose frame is stuck (logged)
    pub(super) stuck: Vec<SceneId>,
    drops: Drops,
    /// since the last second: frames the ME itself missed, and those of scenes on air (with the last one's source)
    skipped: u32,
    missed: u32,
    pub(super) missed_by: Option<Arc<SourceThread>>,
    /// the sources on air and how many frames each had missed by now
    on_air: Vec<(*const SourceThread, u64)>,
    /// this frame's stages so far, the clock that marks them, the per-second sums
    times: Times,
    lap: Lap,
    stats: Stats,
    /// GPU time of the mix, the outputs and the multiview copy (None: not measurable here)
    gpu: Option<GpuTimers>,
    /// The last full second, for the view: set once a second by `end_second`; empty until the first second is over.
    last_second: LastSecond,
}

/// The last full second of an ME, as its view shows it.
#[derive(Clone, Default)]
pub struct LastSecond {
    /// its frame times (`None` until the first second is over)
    pub timing: Option<TimeWindowStats>,
    /// the pictures that did not come over the last minute, up to this second
    pub drops: Drops,
}

impl Health {
    pub fn new(gl: &OffscreenGlContext) -> Health {
        Health {
            crashed: None,
            crashes: 0,
            crashed_scenes: vec![],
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
            last_second: LastSecond::default(),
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

    /// The last full second.
    pub fn last_second(&self) -> &LastSecond {
        &self.last_second
    }

    /// How far the ME got (for a watchdog).
    pub fn progress(&self) -> Arc<AtomicU64> {
        self.lap.last()
    }

    pub fn begin_frame(&mut self) {
        self.times = Times::default();
    }

    /// The stage `stage` ends now.
    pub fn mark(&mut self, stage: Stage) {
        self.lap.mark(&mut self.times, stage);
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

    /// The second is over: `second` its frame times (from `end_frame`), its drops with their cause.
    pub fn end_second(&mut self, second: TimeWindowStats, cause: impl FnOnce(&Health) -> String) {
        let dropped = std::mem::take(&mut self.skipped) + std::mem::take(&mut self.missed);
        let cause = if dropped > 0 { cause(self) } else { String::new() };
        self.drops.add(Instant::now(), dropped, cause);
        self.missed_by = None;
        self.last_second = LastSecond { timing: Some(second), drops: self.drops.clone() };
    }

    /// Counts the frames that sources on air did not get to since the ME's last frame.
    pub fn count_missed<'a>(&mut self, on_air: impl Iterator<Item = &'a Arc<SourceThread>>) {
        let mut now: Vec<(*const SourceThread, u64)> = vec![];
        for source in on_air {
            let (id, missed) = (Arc::as_ptr(source), source.missed());
            if now.iter().any(|(seen, _)| *seen == id) {
                continue;
            }
            // one that just went on air starts counting here
            let new = self.on_air.iter().find(|(before, _)| *before == id).map_or(0, |(_, missed_before)| missed.saturating_sub(*missed_before));
            if new > 0 {
                self.missed += new as u32;
                self.missed_by = Some(source.clone());
            }
            now.push((id, missed));
        }
        self.on_air = now;
    }

    /// The GPU times of an earlier frame, when the timer has them.
    pub fn poll_gpu(&mut self, g: &Gl) {
        let Some(timers) = self.gpu.as_mut() else { return };
        let mut finished = [None; GPU_STAGES.len()];
        timers.poll(g, &mut finished);
        for (stage, time) in GPU_STAGES.iter().zip(finished) {
            if let Some(time) = time {
                self.stats.add_gpu(*stage, time);
            }
        }
    }

    pub fn gpu_begin(&mut self, stage: usize) {
        if let Some(timers) = self.gpu.as_mut() {
            timers.begin(stage);
        }
    }

    pub fn gpu_end(&mut self, stage: usize) {
        if let Some(timers) = self.gpu.as_mut() {
            timers.end(stage);
        }
    }

    /// The ME's own code crashed with `error`.
    pub fn crashed(&mut self, error: String) {
        self.crashed = Some((error, Instant::now()));
    }

    /// The crash of the ME's own code, while it is shown.
    pub(super) fn own_crash(&self) -> Option<String> {
        self.crashed.as_ref().filter(|(_, when)| when.elapsed() <= CRASH_SHOWN).map(|(error, _)| format!("the ME itself {}", error))
    }

    pub fn delete(&mut self) {
        if let Some(timers) = self.gpu.as_mut() {
            timers.delete();
        }
    }
}
