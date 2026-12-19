//! Where a frame's time goes, measured with the clock: consecutive stages (`Lap`), summed up per second (`Stats` →
//! `TimeWindowStats`), a source's cost per second (`CostMeter` → `Cost`). The types and the pure maths are in
//! laterna-algo-frametime; this is the part that reads `Instant::now()`.

use std::time::Instant;

use laterna_algo_frametime::{Cost, Stage, TimeWindowStats, Times, STAGES};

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
    pub fn end_frame(&mut self, t: &Times, interval_ms: f32, late: bool) -> Option<TimeWindowStats> {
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
        let w = TimeWindowStats {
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
    use laterna_algo_frametime::describe;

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
