//! Where a frame's time goes, measured with the clock: consecutive stages (`Lap`), summed up per second (`Stats` →
//! `TimeWindowStats`), a source's cost per second (`CostMeter` → `Cost`). The types and the pure maths are in
//! laterna-algo-frametime; this is the part that reads `Instant::now()`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, STAGES, Stage, TimeWindowStats, Times};

/// How long a window of statistics lasts.
const WINDOW: Duration = Duration::from_secs(1);

/// Measures consecutive stages: each `mark` books the time since the previous one.
pub struct Lap {
    previous: Instant,
    /// counts the marks (above the lowest 8 bits) and holds the stage marked last (the lowest 8 bits)
    last: Arc<AtomicU64>,
}

impl Default for Lap {
    fn default() -> Self {
        Lap { previous: Instant::now(), last: Default::default() }
    }
}

impl Lap {
    pub fn mark(&mut self, times: &mut Times, stage: Stage) {
        let now = Instant::now();
        times.0[stage as usize] += now - self.previous;
        self.previous = now;
        let marks = self.last.load(Ordering::Relaxed) >> 8;
        self.last.store((marks + 1) << 8 | stage as u64, Ordering::Relaxed);
    }

    /// Changes with every mark; its lowest 8 bits are the stage marked last.
    pub fn last(&self) -> Arc<AtomicU64> {
        self.last.clone()
    }
}

/// The mean of `count` summed up (zero for none).
fn mean(sum: Duration, count: u32) -> Duration {
    sum / count.max(1)
}

/// An ME's frames of the current window, summed up.
pub struct Stats {
    since: Instant,
    frames: u32,
    late: u32,
    longest: Duration,
    sum: Times,
    worst: Times,
    gpu_sum: Times,
    gpu_count: [u32; STAGES],
}

impl Default for Stats {
    fn default() -> Self {
        Stats { since: Instant::now(), frames: 0, late: 0, longest: Duration::ZERO, sum: Times::default(), worst: Times::default(), gpu_sum: Times::default(), gpu_count: [0; STAGES] }
    }
}

impl Stats {
    /// A GPU result for `stage` (whenever it arrives).
    pub fn add_gpu(&mut self, stage: Stage, time: Duration) {
        self.gpu_sum.0[stage as usize] += time;
        self.gpu_count[stage as usize] += 1;
    }

    /// A frame's stages and the interval since the previous frame (`late`: it came too late); once a second the
    /// window that ends here.
    pub fn end_frame(&mut self, times: &Times, interval: Duration, late: bool) -> Option<TimeWindowStats> {
        self.frames += 1;
        self.late += late as u32;
        self.longest = self.longest.max(interval);
        for (sum, time) in self.sum.0.iter_mut().zip(times.0) {
            *sum += time;
        }
        if times.work() > self.worst.work() {
            self.worst = *times;
        }
        let elapsed = self.since.elapsed();
        if elapsed < WINDOW {
            return None;
        }
        let window = TimeWindowStats {
            fps: (self.frames as f64 / elapsed.as_secs_f64()) as f32,
            late: self.late,
            longest: self.longest,
            mean: Times(std::array::from_fn(|i| mean(self.sum.0[i], self.frames))),
            worst: self.worst,
            gpu: std::array::from_fn(|i| (self.gpu_count[i] > 0).then(|| mean(self.gpu_sum.0[i], self.gpu_count[i]))),
        };
        *self = Stats::default();
        Some(window)
    }
}

/// Collects a source's frames into a `Cost` once a second.
pub struct CostMeter {
    since: Instant,
    frames: u32,
    sum: Duration,
    cpu: Duration,
    max: Duration,
    turn: Duration,
    gpu: Duration,
    gpu_count: u32,
}

impl Default for CostMeter {
    fn default() -> Self {
        CostMeter { since: Instant::now(), frames: 0, sum: Duration::ZERO, cpu: Duration::ZERO, max: Duration::ZERO, turn: Duration::ZERO, gpu: Duration::ZERO, gpu_count: 0 }
    }
}

impl CostMeter {
    /// A rendered frame: its time, the CPU time of its thread in it, and the wait for the GPU turn before it.
    pub fn add(&mut self, took: Duration, cpu: Duration, turn: Duration) {
        self.cpu += cpu;
        self.frames += 1;
        self.sum += took;
        self.max = self.max.max(took);
        self.turn += turn;
    }

    /// A GPU result for a frame (whenever it arrives).
    pub fn add_gpu(&mut self, time: Duration) {
        self.gpu += time;
        self.gpu_count += 1;
    }

    /// Once a second (with no frame rendered too: fps 0).
    pub fn window(&mut self) -> Option<Cost> {
        let elapsed = self.since.elapsed();
        if elapsed < WINDOW {
            return None;
        }
        let cost = Cost {
            mean: mean(self.sum, self.frames),
            cpu: mean(self.cpu, self.frames),
            max: self.max,
            turn: mean(self.turn, self.frames),
            fps: (self.frames as f64 / elapsed.as_secs_f64()) as f32,
            gpu: (self.gpu_count > 0).then(|| mean(self.gpu, self.gpu_count)),
        };
        *self = CostMeter::default();
        Some(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laterna_algo_frametime::describe;

    #[test]
    fn stages_add_up_per_second() {
        let ms = Duration::from_millis;
        let mut t = Times::default();
        let mut lap = Lap::default();
        std::thread::sleep(ms(3));
        lap.mark(&mut t, Stage::Compose);
        lap.mark(&mut t, Stage::Outputs);
        assert!(t.get(Stage::Compose) >= Duration::from_micros(2500) && t.get(Stage::Outputs) < ms(1));
        let idle = Times(std::array::from_fn(|i| if Stage::ALL[i].idle() { ms(10) } else { Duration::ZERO }));
        assert_eq!(idle.work(), Duration::ZERO, "idle stages are not work");
        let mut s = Stats { since: Instant::now() - Duration::from_secs(2), ..Default::default() };
        s.add_gpu(Stage::Compose, ms(1));
        s.add_gpu(Stage::Compose, ms(3));
        let w = s.end_frame(&t, ms(20), true).unwrap();
        assert_eq!(w.gpu[Stage::Compose as usize], Some(ms(2)));
        assert_eq!(w.gpu[Stage::Outputs as usize], None);
        assert_eq!((w.late, w.longest), (1, ms(20)));
        assert_eq!(w.worst, t);
        assert!(w.fps > 0.0 && w.fps < 1.0);
        assert!(describe(&t).starts_with("mix "));
    }
}
