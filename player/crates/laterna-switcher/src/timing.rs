//! Where a frame's time goes, measured with the clock: consecutive stages (`Lap`), summed up per second (`Stats` →
//! `TimeWindowStats`), a source's cost per second (`CostMeter` → `Cost`). The types and the pure maths are in
//! laterna-algo-frametime; this is the part that reads `Instant::now()`.

use std::time::{Duration, Instant};

use laterna_algo_frametime::{Cost, Stage, TimeWindowStats, Times, STAGES};

/// How long a window of statistics lasts.
const WINDOW: Duration = Duration::from_secs(1);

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
        times.0[s as usize] += now - self.0;
        self.0 = now;
        let n = self.1.load(std::sync::atomic::Ordering::Relaxed) >> 8;
        self.1.store((n + 1) << 8 | s as u64, std::sync::atomic::Ordering::Relaxed);
    }

    /// Changes with every mark; its lowest 8 bits are the stage marked last.
    pub fn last(&self) -> std::sync::Arc<std::sync::atomic::AtomicU64> {
        self.1.clone()
    }
}

/// The mean of `n` summed up (zero for none).
fn mean(sum: Duration, n: u32) -> Duration {
    sum / n.max(1)
}

pub struct Stats {
    since: Instant,
    frames: u32,
    late: u32,
    longest: Duration,
    sum: Times,
    worst: Times,
    gpu_sum: Times,
    gpu_n: [u32; STAGES],
}

impl Default for Stats {
    fn default() -> Self {
        Stats { since: Instant::now(), frames: 0, late: 0, longest: Duration::ZERO, sum: Times::default(), worst: Times::default(), gpu_sum: Times::default(), gpu_n: [0; STAGES] }
    }
}

impl Stats {
    /// A GPU result for stage `s` (whenever it arrives).
    pub fn add_gpu(&mut self, s: Stage, t: Duration) {
        self.gpu_sum.0[s as usize] += t;
        self.gpu_n[s as usize] += 1;
    }

    /// A frame's stages and the interval since the previous frame (`late`: it came too late); once a second the
    /// window that ends here.
    pub fn end_frame(&mut self, t: &Times, interval: Duration, late: bool) -> Option<TimeWindowStats> {
        self.frames += 1;
        self.late += late as u32;
        self.longest = self.longest.max(interval);
        for (s, v) in self.sum.0.iter_mut().zip(t.0) {
            *s += v;
        }
        if t.work() > self.worst.work() {
            self.worst = *t;
        }
        let el = self.since.elapsed();
        if el < WINDOW {
            return None;
        }
        let w = TimeWindowStats {
            fps: (self.frames as f64 / el.as_secs_f64()) as f32,
            late: self.late,
            longest: self.longest,
            mean: Times(std::array::from_fn(|i| mean(self.sum.0[i], self.frames))),
            worst: self.worst,
            gpu: std::array::from_fn(|i| (self.gpu_n[i] > 0).then(|| mean(self.gpu_sum.0[i], self.gpu_n[i]))),
        };
        *self = Stats::default();
        Some(w)
    }
}

/// Collects a source's frames into a `Cost` once a second.
pub struct CostMeter {
    since: Instant,
    n: u32,
    sum: Duration,
    cpu: Duration,
    max: Duration,
    turn: Duration,
    gpu: Duration,
    gpu_n: u32,
}

impl Default for CostMeter {
    fn default() -> Self {
        CostMeter { since: Instant::now(), n: 0, sum: Duration::ZERO, cpu: Duration::ZERO, max: Duration::ZERO, turn: Duration::ZERO, gpu: Duration::ZERO, gpu_n: 0 }
    }
}

impl CostMeter {
    /// A rendered frame: its time, the CPU time of its thread in it, and the wait for the GPU turn before it.
    pub fn add(&mut self, took: Duration, cpu: Duration, turn: Duration) {
        self.cpu += cpu;
        self.n += 1;
        self.sum += took;
        self.max = self.max.max(took);
        self.turn += turn;
    }
    pub fn add_gpu(&mut self, t: Duration) {
        self.gpu += t;
        self.gpu_n += 1;
    }
    /// Once a second (with no frame rendered too: fps 0).
    pub fn window(&mut self) -> Option<Cost> {
        let el = self.since.elapsed();
        if el < WINDOW {
            return None;
        }
        let c = Cost {
            mean: mean(self.sum, self.n),
            cpu: mean(self.cpu, self.n),
            max: self.max,
            turn: mean(self.turn, self.n),
            fps: (self.n as f64 / el.as_secs_f64()) as f32,
            gpu: (self.gpu_n > 0).then(|| mean(self.gpu, self.gpu_n)),
        };
        *self = CostMeter::default();
        Some(c)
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
