//! CABLES.Timer, the patch timeline clock.

/// CABLES.Timer: the patch timeline clock (patch.timer). Times in seconds.
#[derive(Clone, Debug)]
pub struct Timer {
    time_start: f64,
    time_offset: f64,
    current: f64,
    last: f64,
    paused: bool,
    delay: f64,
    /// timer.overwriteTime (>= 0 overrides the clock)
    overwrite: f64,
    ts: f64,
}

impl Default for Timer {
    fn default() -> Self {
        Timer { time_start: 0.0, time_offset: 0.0, current: 0.0, last: 0.0, paused: true, delay: 0.0, overwrite: -1.0, ts: 0.0 }
    }
}

impl Timer {
    fn now(&self) -> f64 {
        self.ts
    }
    fn raw(&mut self) -> f64 {
        self.last = self.now() - self.time_start;
        self.last + self.time_offset
    }
    /// timer.update(timestamp)
    pub fn update(&mut self, now: f64) {
        self.ts = now;
        if !self.paused {
            self.current = self.raw();
        }
    }
    pub fn time(&self) -> f64 {
        if self.overwrite >= 0.0 { self.overwrite - self.delay } else { self.current - self.delay }
    }
    pub fn is_playing(&self) -> bool {
        !self.paused
    }
    /// timer.overwriteTime: `time()` is `t` from now on, if it is >= 0 (None: the clock's again).
    pub fn overwrite(&mut self, t: Option<f64>) {
        self.overwrite = t.unwrap_or(-1.0);
    }
    pub fn play(&mut self) {
        self.time_start = self.now();
        self.paused = false;
    }
    /// play() at an explicit clock reading (the patch constructor's performance.now())
    pub fn play_at(&mut self, now: f64) {
        self.ts = now;
        self.play();
    }
    /// timer.togglePlay()
    pub fn toggle_play(&mut self) {
        if self.paused { self.play() } else { self.pause() }
    }
    pub fn pause(&mut self) {
        self.time_offset = self.current;
        self.paused = true;
    }
    /// timer.setTime(t)
    pub fn set_time(&mut self, t: f64) {
        let t = t.max(0.0);
        self.time_start = self.now();
        self.time_offset = t;
        self.current = t;
    }
    pub fn set_delay(&mut self, d: f64) {
        self.delay = d;
    }
}
