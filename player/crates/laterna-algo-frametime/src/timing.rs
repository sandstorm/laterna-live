//! Where a frame's time goes: a frame's named stages (`Stage`), the time per stage (`Times`), statistics over a
//! time window (`TimeWindowStats`, the caller chooses its length: mean per stage, the slowest frame's stages, fps,
//! late frames), pictures dropped over the last minute (`Drops`), how full each part of a frame is (`Load`) and a
//! source's cost (`Cost`). It reads no clock: times come in as arguments.
//!
//! An ME (sources mixed into outputs) goes through these stages every frame. Idle stages (waiting for the show clock,
//! the next frame or the display's refresh) are time the ME has to spare, not cost.
//! GPU time is added per stage where the context can measure it.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// waiting for the show clock's tick (an ME that follows it)
    Clock,
    /// waiting for this thread's turn on the GPU (serialized GL: the other MEs and sources render meanwhile)
    Turn,
    /// commands (cue, take, values) and transitions
    Commands,
    /// patches that finished loading put in place, the sources asked for their next frame
    Sources,
    /// the PGM / PVW mix and the key layers into every feed that is used
    Compose,
    /// DeckLink, Syphon, PNG (a DeckLink card's full queue paces the ME here)
    Outputs,
    /// the output window's swap: with vsync nearly all of it waits for the display's next refresh
    Window,
    /// the copy for the multiview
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

/// The time per stage.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Times(pub [Duration; STAGES]);

impl Times {
    pub fn get(&self, s: Stage) -> Duration {
        self.0[s as usize]
    }
    /// The stages that are work (not idle), summed.
    pub fn work(&self) -> Duration {
        Stage::ALL.iter().filter(|s| !s.idle()).map(|s| self.get(*s)).sum()
    }
}

/// Frame statistics over a time window. The caller chooses its length (e.g. one second) and
/// fills in `fps` for it.
#[derive(Clone, Copy, Default, Debug)]
pub struct TimeWindowStats {
    pub fps: f32,
    /// frames later than 1.5 periods
    pub late: u32,
    /// the longest frame interval
    pub longest: Duration,
    /// per stage, the mean per frame
    pub mean: Times,
    /// the stages of the frame with the most work
    pub worst: Times,
    /// GPU time per stage (mean of the results that came in; None: not measured)
    pub gpu: [Option<Duration>; STAGES],
}

/// Pictures that were due on air and did not come (the ME missed its time, or the patch was not done with its frame),
/// over the last minute.
#[derive(Clone, Default, Debug)]
pub struct Drops {
    seconds: VecDeque<(Instant, u32)>,
    /// what the last ones came from
    cause: String,
    /// since the start: all of them, and how many times (once a second) they were counted
    total: u64,
    seconds_seen: u64,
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
    /// What the last ones came from.
    pub fn cause(&self) -> &str {
        &self.cause
    }
    /// All of them since the start.
    pub fn total(&self) -> u64 {
        self.total
    }
    /// How many times (once a second) they were counted.
    pub fn seconds_seen(&self) -> u64 {
        self.seconds_seen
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
    /// How long ago the last one came (None: none in the last minute).
    pub fn last(&self, now: Instant) -> Option<Duration> {
        self.seconds.back().map(|(t, _)| now.saturating_duration_since(*t)).filter(|s| *s < Duration::from_secs(60))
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

/// "sources 3.1, mix 1.2, …" (ms; the stages over 0.05 ms).
pub fn describe(t: &Times) -> String {
    Stage::ALL.iter().filter(|s| t.get(**s) >= Duration::from_micros(50)).map(|s| format!("{} {:.1}", s.name(), t.get(*s).as_secs_f64() * 1000.0)).collect::<Vec<_>>().join(", ")
}

/// A source's cost over the last second: time per rendered frame and frames rendered per second.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Cost {
    /// from the start of a frame to its end (the mean)
    pub mean: Duration,
    /// of that, what its thread computed (the rest it waited: locks in the graphics driver, files)
    pub cpu: Duration,
    /// the longest frame
    pub max: Duration,
    /// waiting for the GPU turn before rendering (serialized GL)
    pub turn: Duration,
    pub fps: f32,
    /// GPU time per rendered frame (None: not measured)
    pub gpu: Option<Duration>,
}

impl Cost {
    /// Most of a frame's time is waiting, not work.
    pub fn waits(&self) -> bool {
        self.cpu < self.mean / 2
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
        assert_eq!((d.last_minute(s(40)), d.last(s(40)), d.cause.as_str()), (3, Some(Duration::from_secs(10)), "b"));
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
}
