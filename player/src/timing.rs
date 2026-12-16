//! Where a frame's time goes: named stages, measured with one clock read per stage (`Lap`), summed up per second
//! (`Stats` → `Window`: mean per stage, the slowest frame's stages, fps, late frames). CPU time on the measuring
//! thread: GPU work shows up where something waits for it (a swap, a readback, a fence).
//!
//! The switcher's MEs (live/bus.rs) mark these stages; the web page draws them as a bar against the frame period.
//! Idle stages (waiting for the show clock, the next frame or the display's refresh) are time the ME has to spare, not cost.
//! GPU time (gpu_timer.rs) is added per stage where the context can measure it; it arrives a frame or two late,
//! so it is averaged over the results that came in during the second.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// waiting for the show clock's tick (an ME that follows it)
    Clock,
    /// waiting for this thread's turn on the GPU (serialized GL: the other MEs and sources render meanwhile)
    Turn,
    /// operator commands, the demo show, transitions
    Commands,
    /// patches that finished loading put in place, the sources asked for their next frame
    Sources,
    /// the PGM / PVW mix and the key layers into every feed that is used
    Compose,
    /// DeckLink, Syphon, PNG (a DeckLink card's full queue paces the ME here)
    Outputs,
    /// the output window's swap: with vsync nearly all of it waits for the display's next refresh
    Window,
    /// the copy for the multiview and the web page's tally
    Multiview,
    /// sleeping until the next frame is due (the ME paces itself)
    Pace,
}

pub const STAGES: usize = 9;

impl Stage {
    pub const ALL: [Stage; STAGES] = [Stage::Clock, Stage::Turn, Stage::Commands, Stage::Sources, Stage::Compose, Stage::Outputs, Stage::Window, Stage::Multiview, Stage::Pace];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Clock => "clock",
            Stage::Turn => "gpu turn",
            Stage::Commands => "commands",
            Stage::Sources => "sources",
            Stage::Compose => "mix",
            Stage::Outputs => "outputs",
            Stage::Window => "window",
            Stage::Multiview => "multiview",
            Stage::Pace => "pace",
        }
    }

    /// Spare time, not work.
    pub fn idle(self) -> bool {
        matches!(self, Stage::Clock | Stage::Window | Stage::Pace)
    }
}

/// Milliseconds per stage.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Times(pub [f32; STAGES]);

impl Times {
    pub fn get(&self, s: Stage) -> f32 {
        self.0[s as usize]
    }
    /// The stages that are work (not idle), summed.
    pub fn work(&self) -> f32 {
        Stage::ALL.iter().filter(|s| !s.idle()).map(|s| self.get(*s)).sum()
    }
}

/// Measures consecutive stages: each `mark` books the time since the previous one.
pub struct Lap(Instant, std::sync::Arc<std::sync::atomic::AtomicU64>);

impl Default for Lap {
    fn default() -> Self {
        Lap(Instant::now(), Default::default())
    }
}

impl Lap {
    pub fn mark(&mut self, times: &mut Times, s: Stage) {
        let now = Instant::now();
        times.0[s as usize] += (now - self.0).as_secs_f32() * 1000.0;
        self.0 = now;
        let n = self.1.load(std::sync::atomic::Ordering::Relaxed) >> 8;
        self.1.store((n + 1) << 8 | s as u64, std::sync::atomic::Ordering::Relaxed);
    }

    /// Changes with every mark; its lowest 8 bits are the stage marked last (live/watchdog.rs).
    pub fn last(&self) -> std::sync::Arc<std::sync::atomic::AtomicU64> {
        self.1.clone()
    }
}

/// One second of frames.
#[derive(Clone, Copy, Default, Debug)]
pub struct Window {
    pub fps: f32,
    /// frames later than 1.5 periods
    pub late: u32,
    /// the longest frame interval, ms
    pub worst_ms: f32,
    /// per stage, ms per frame
    pub mean: Times,
    /// the stages of the frame with the most work
    pub worst: Times,
    /// GPU ms per stage (mean of the results that came in; None: not measured)
    pub gpu: [Option<f32>; STAGES],
}

pub struct Stats {
    since: Instant,
    frames: u32,
    late: u32,
    worst_ms: f32,
    sum: [f64; STAGES],
    worst: Times,
    gpu_sum: [f64; STAGES],
    gpu_n: [u32; STAGES],
}

impl Default for Stats {
    fn default() -> Self {
        Stats { since: Instant::now(), frames: 0, late: 0, worst_ms: 0.0, sum: [0.0; STAGES], worst: Times::default(), gpu_sum: [0.0; STAGES], gpu_n: [0; STAGES] }
    }
}

impl Stats {
    /// A GPU result for stage `s` (whenever it arrives).
    pub fn add_gpu(&mut self, s: Stage, ms: f32) {
        self.gpu_sum[s as usize] += ms as f64;
        self.gpu_n[s as usize] += 1;
    }

    /// A frame's stages and the interval since the previous frame (`late`: it came too late); once a second the
    /// window that ends here.
    pub fn end_frame(&mut self, t: &Times, interval_ms: f32, late: bool) -> Option<Window> {
        self.frames += 1;
        self.late += late as u32;
        self.worst_ms = self.worst_ms.max(interval_ms);
        for (s, v) in self.sum.iter_mut().zip(t.0) {
            *s += v as f64;
        }
        if t.work() > self.worst.work() {
            self.worst = *t;
        }
        let el = self.since.elapsed().as_secs_f64();
        if el < 1.0 {
            return None;
        }
        let n = self.frames.max(1) as f64;
        let w = Window {
            fps: (self.frames as f64 / el) as f32,
            late: self.late,
            worst_ms: self.worst_ms,
            mean: Times(std::array::from_fn(|i| (self.sum[i] / n) as f32)),
            worst: self.worst,
            gpu: std::array::from_fn(|i| (self.gpu_n[i] > 0).then(|| (self.gpu_sum[i] / self.gpu_n[i] as f64) as f32)),
        };
        *self = Stats::default();
        Some(w)
    }
}

/// Pictures that were due on air and did not come (the ME missed its time, or the patch was not done with its frame),
/// over the last minute.
#[derive(Clone, Default, Debug)]
pub struct Drops {
    seconds: VecDeque<(Instant, u32)>,
    /// what the last ones came from
    pub cause: String,
    /// since the start: all of them, and how many times (once a second) they were counted
    pub total: u64,
    pub seconds_seen: u64,
}

impl Drops {
    pub fn add(&mut self, now: Instant, n: u32, cause: String) {
        self.total += n as u64;
        self.seconds_seen += 1;
        self.seconds.retain(|(t, _)| now - *t < Duration::from_secs(60));
        if n > 0 {
            self.seconds.push_back((now, n));
            self.cause = cause;
        }
    }
    pub fn last_minute(&self, now: Instant) -> u32 {
        self.seconds.iter().filter(|(t, _)| now.saturating_duration_since(*t) < Duration::from_secs(60)).map(|(_, n)| n).sum()
    }
    /// Each second of the last minute, the oldest first.
    pub fn recent(&self, now: Instant) -> Vec<u32> {
        let mut r = vec![0; 60];
        for (t, n) in &self.seconds {
            let ago = now.saturating_duration_since(*t).as_secs() as usize;
            if ago < r.len() {
                r[59 - ago] += n;
            }
        }
        r
    }
    /// Seconds since the last one (None: none in the last minute).
    pub fn last(&self, now: Instant) -> Option<f64> {
        self.seconds.back().map(|(t, _)| now.saturating_duration_since(*t).as_secs_f64()).filter(|s| *s < 60.0)
    }
}

/// How much of its limit (1.0) each part of a frame uses. The parts run at the same time, so the fullest one decides
/// how much room is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    /// the patch on air (its own thread, computing or waiting), of the time it has per render
    pub patch: f32,
    /// CPU of the ME's thread (mix, outputs)
    pub mixer: f32,
    /// the GPU, for everything that runs: all patches and MEs share it (None: the patch's is not measured)
    pub gpu: Option<f32>,
}

impl Load {
    /// What is left, and the part that limits it.
    pub fn headroom(&self) -> (f32, &'static str) {
        let all = [(self.gpu.unwrap_or(0.0), "GPU"), (self.patch, "patch"), (self.mixer, "mixer CPU")];
        let (used, what) = all.into_iter().fold((0.0, "GPU"), |a, b| if b.0 > a.0 { b } else { a });
        ((1.0 - used).max(0.0), what)
    }
}

/// "sources 3.1, mix 1.2, …" (the stages over 0.05 ms).
pub fn describe(t: &Times) -> String {
    Stage::ALL.iter().filter(|s| t.get(**s) >= 0.05).map(|s| format!("{} {:.1}", s.name(), t.get(*s))).collect::<Vec<_>>().join(", ")
}

/// A source's cost over the last second: CPU ms per rendered frame and frames rendered per second.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Cost {
    /// from the start of a frame to its end
    pub mean_ms: f32,
    /// of that, what its thread computed (the rest it waited: locks in the graphics driver, files)
    pub cpu_ms: f32,
    pub max_ms: f32,
    /// waiting for the GPU turn before rendering (serialized GL)
    pub turn_ms: f32,
    pub fps: f32,
    /// GPU ms per rendered frame (None: not measured)
    pub gpu_ms: Option<f32>,
}

impl Cost {
    /// Most of a frame's time is waiting, not work.
    pub fn waits(&self) -> bool {
        self.cpu_ms < 0.5 * self.mean_ms
    }
}

/// Collects a source's frames into a `Cost` once a second.
pub struct CostMeter {
    since: Instant,
    n: u32,
    sum: f64,
    cpu: f64,
    max: f32,
    turn: f64,
    gpu: f64,
    gpu_n: u32,
}

impl Default for CostMeter {
    fn default() -> Self {
        CostMeter { since: Instant::now(), n: 0, sum: 0.0, cpu: 0.0, max: 0.0, turn: 0.0, gpu: 0.0, gpu_n: 0 }
    }
}

impl CostMeter {
    pub fn add(&mut self, ms: f32, cpu_ms: f32, turn_ms: f32) {
        self.cpu += cpu_ms as f64;
        self.n += 1;
        self.sum += ms as f64;
        self.max = self.max.max(ms);
        self.turn += turn_ms as f64;
    }
    pub fn add_gpu(&mut self, ms: f32) {
        self.gpu += ms as f64;
        self.gpu_n += 1;
    }
    /// Once a second (with no frame rendered too: fps 0).
    pub fn window(&mut self) -> Option<Cost> {
        let el = self.since.elapsed().as_secs_f64();
        if el < 1.0 {
            return None;
        }
        let n = self.n.max(1) as f64;
        let gpu_ms = (self.gpu_n > 0).then(|| (self.gpu / self.gpu_n as f64) as f32);
        let c = Cost { mean_ms: (self.sum / n) as f32, cpu_ms: (self.cpu / n) as f32, max_ms: self.max, turn_ms: (self.turn / n) as f32, fps: (self.n as f64 / el) as f32, gpu_ms };
        *self = CostMeter::default();
        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_of_the_last_minute() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut d = Drops::default();
        d.add(s(0), 0, "nothing".into());
        assert_eq!((d.last_minute(s(1)), d.last(s(1))), (0, None));
        d.add(s(1), 2, "a".into());
        d.add(s(30), 1, "b".into());
        d.add(s(31), 0, "c".into());
        assert_eq!((d.last_minute(s(40)), d.last(s(40)), d.cause.as_str()), (3, Some(10.0), "b"));
        let r = d.recent(s(31));
        assert_eq!((r.len(), r[58], r[29], r.iter().sum::<u32>()), (60, 1, 2, 3));
        assert_eq!(d.last_minute(s(62)), 1, "the first are over a minute old");
        assert_eq!((d.last_minute(s(95)), d.last(s(95))), (0, None));
    }

    #[test]
    fn headroom_is_what_the_fullest_part_leaves() {
        assert_eq!(Load { patch: 0.25, mixer: 0.1, gpu: Some(0.5) }.headroom(), (0.5, "GPU"));
        assert_eq!(Load { patch: 0.75, mixer: 0.1, gpu: None }.headroom(), (0.25, "patch"));
        assert_eq!(Load { patch: 1.5, mixer: 0.1, gpu: None }.headroom(), (0.0, "patch"));
    }

    #[test]
    fn stages_add_up_per_second() {
        let mut t = Times::default();
        let mut lap = Lap::default();
        std::thread::sleep(std::time::Duration::from_millis(3));
        lap.mark(&mut t, Stage::Compose);
        lap.mark(&mut t, Stage::Outputs);
        assert!(t.get(Stage::Compose) >= 2.5 && t.get(Stage::Outputs) < 1.0);
        let idle = Times(std::array::from_fn(|i| if Stage::ALL[i].idle() { 10.0 } else { 0.0 }));
        assert_eq!(idle.work(), 0.0, "idle stages are not work");
        let mut s = Stats { since: Instant::now() - std::time::Duration::from_secs(2), ..Default::default() };
        s.add_gpu(Stage::Compose, 1.0);
        s.add_gpu(Stage::Compose, 3.0);
        let w = s.end_frame(&t, 20.0, true).unwrap();
        assert_eq!(w.gpu[Stage::Compose as usize], Some(2.0));
        assert_eq!(w.gpu[Stage::Outputs as usize], None);
        assert_eq!(w.late, 1);
        assert_eq!(w.worst, t);
        assert!(w.fps > 0.0 && w.fps < 1.0);
        assert!(describe(&t).starts_with("mix "));
    }
}
