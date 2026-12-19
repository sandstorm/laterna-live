//! A source: what renders a scene (a column of the grid), on its own thread (thread.rs) with its own GL context (in the
//! MEs' share group). Loading a scene (JSON, ops, shaders, images, fonts) and rendering a heavy one then stall only this
//! thread: the ME keeps mixing and presenting the program at its pace, with the newest frame each source has.
//!
//! The MEs `tick` their sources with the show clock's tick; a source renders one frame per tick (skipping ticks
//! it is too slow for), however many MEs use it (sources.rs shares one source between MEs of the same size), into
//! a ring of four shared textures and publishes it (frame_ring.rs: GPU fences, no CPU waits), like the ME does for
//! the UI. Each ME reads the newest one (`acquire` .. `release` around its frame, as its own reader): one frame of
//! latency, no waiting.
//!
//! A scene can be capped (the show's state, set per scene on the web page): it renders at most `fps` frames a second,
//! e.g. a slow background at 2. Between its renders it either holds the last frame or, with `blend`, crossfades
//! from the previous render to the newest over the interval (one interval behind, smooth for slow pictures): a
//! cheap blend per tick instead of the whole scene. Each second the source sums up its cost (CPU ms per frame,
//! frames rendered) for the page.
//!
//! A scene that crashes (a panic in its content) takes only itself down: its status is Failed, its last frame stays for
//! the MEs that show it, and loading the scene again makes a new source. Not caught: a stack overflow, a crash in
//! the GL driver or a decoder.
//!
//! A scene that hangs: content that runs live ends endless loops itself (`Content::set_live`). A thread stuck anywhere
//! else (a video, the GL driver) cannot be ended: `stuck` says so, its last frame stays, and cueing the scene again
//! loads a new copy. With serialized GL it can hold the GL turn, and then all MEs wait for it.
//!
//! Dropping the last handle ends the thread without waiting for it (it frees its GL objects and needs GL turns
//! for that); `join_orphans` waits for those at the end (not for a stuck one).

mod thread;
#[cfg(test)]
pub mod testing;

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use laterna_algo_frametime::Cost;
use laterna_base_gl::{Gl, GLuint, ShareGroup};
use laterna_content::Param;
use laterna_core::content_loader::ContentLoader;

use super::beat::{Beat, Follow};
use super::clock::Tick;
use super::frame_ring::{FrameRing, RING};
use super::me::Log;
pub use laterna_core::show_state::{FrameRateCap, RenderScale};

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Loading,
    Ready,
    /// did not load, or crashed later (then its last frame is still there)
    Failed(String),
}

/// Runs `f`; a panic in it is an error with the panic's message (the panic hook has printed where).
pub(super) fn catch<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| {
        let text = p.downcast_ref::<String>().map(String::as_str).or(p.downcast_ref::<&str>().copied());
        format!("crashed: {}", text.unwrap_or("unknown panic"))
    })
}

/// name -> what it follows
pub type Follows = Arc<Vec<(String, Follow)>>;

/// Every scene's first control: how strongly the beat and the sound move it, both the values that follow them and what
/// the scene hears itself (0..2, 1: as it is).
pub const AUDIO: &str = "@audio";

/// A frame that takes longer than this is stuck.
const STUCK: Duration = Duration::from_secs(3);

/// How long the end waits for the threads of dropped sources.
const ORPHANS_WAIT: Duration = Duration::from_secs(10);

/// What the handle and its thread share, behind the mutex.
struct SourceState {
    status: Status,
    /// since when it renders its current frame (waiting for a GL turn does not count)
    busy: Option<Instant>,
    /// the ME's frame counter: a new value asks for a frame
    tick: Tick,
    /// a tick its thread has not rendered yet (two MEs showing it ask for the same one)
    fresh: bool,
    quit: bool,
    /// restart at take: render nothing after the first frame until taken
    held: bool,
    /// the scene's time starts again at the next frame (a take, a hot cut)
    restart_clock: bool,
    textures: [GLuint; RING],
    cap: FrameRateCap,
    /// the last frame's render time
    ms: f64,
    /// the last second's
    cost: Option<Cost>,
    /// load time
    load_ms: f64,
    /// "unsupported: ..." from the load report
    load_note: Option<String>,
    /// parameter values to set (the switcher's `onAir`, the SEL strip's controls), before the next frame
    vars: Vec<(String, serde_json::Value)>,
    /// the values that follow the beat or the sound, worked out at each frame
    follows: Follows,
    beat: Option<Arc<Beat>>,
    /// its controls (after loading)
    params: Vec<Param>,
    /// the scene's out animation: the number variable `outSeconds` it sets (as of its last frame)
    out_seconds: Option<f64>,
    /// frames it did not get to: the next one was due while it had not begun (not counted for a capped scene, which
    /// does not render every one)
    missed: u64,
}

impl SourceState {
    fn new(held: bool) -> SourceState {
        SourceState {
            status: Status::Loading,
            busy: None,
            tick: Tick::default(),
            fresh: false,
            quit: false,
            held,
            restart_clock: false,
            textures: [0; RING],
            cap: FrameRateCap::default(),
            ms: 0.0,
            cost: None,
            load_ms: 0.0,
            load_note: None,
            vars: vec![],
            follows: Default::default(),
            beat: None,
            params: vec![],
            out_seconds: None,
            missed: 0,
        }
    }
}

/// What the handle and its thread share.
struct ThreadLink {
    state: Mutex<SourceState>,
    wake: Condvar,
    frames: FrameRing,
}

/// What a new source renders: the scene's id, its file and how to load it, at which size and scale.
pub struct SourceSpec {
    pub name: String,
    pub file: PathBuf,
    pub loader: Arc<dyn ContentLoader>,
    pub size: (i32, i32),
    pub scale: RenderScale,
    /// waits at its first frame until `start`
    pub held: bool,
}

/// The handle of a source thread (the MEs' side).
pub struct SourceThread {
    pub name: String,
    /// the size it renders at (set at the start: another one is another source)
    pub scale: RenderScale,
    shared: Arc<ThreadLink>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SourceThread {
    /// Starts loading on a new thread (returns at once; see `status`).
    pub fn spawn(spec: SourceSpec, group: ShareGroup, log: Log, tag: String) -> Result<SourceThread, String> {
        let shared = Arc::new(ThreadLink { state: Mutex::new(SourceState::new(spec.held)), wake: Condvar::new(), frames: FrameRing::default() });
        let (sh, name, scale) = (shared.clone(), spec.name.clone(), spec.scale);
        let thread = std::thread::Builder::new()
            .name(format!("source {}", name))
            .stack_size(thread::STACK)
            .spawn(move || {
                let r = catch(|| thread::run(&sh, &spec, group, &log, &tag));
                if let Err(e) = r.and_then(|r| r) {
                    sh.state.lock().unwrap_or_else(|e| e.into_inner()).status = Status::Failed(e);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(SourceThread { name, scale, shared, thread: Some(thread) })
    }

    fn state(&self) -> std::sync::MutexGuard<'_, SourceState> {
        self.shared.state.lock().unwrap()
    }

    pub fn status(&self) -> Status {
        self.state().status.clone()
    }
    pub fn load_note(&self) -> Option<String> {
        self.state().load_note.clone()
    }
    pub fn load_ms(&self) -> f64 {
        self.state().load_ms
    }
    pub fn ms(&self) -> f64 {
        self.state().ms
    }
    /// Frames it did not get to, since it was loaded.
    pub fn missed(&self) -> u64 {
        self.state().missed
    }
    /// The last second's cost (None in the first second).
    pub fn cost(&self) -> Option<Cost> {
        self.state().cost
    }
    pub fn held(&self) -> bool {
        self.state().held
    }

    /// Asks for the next frame (`cap`: how often the scene renders).
    pub fn tick(&self, tick: Tick, cap: FrameRateCap) {
        let mut s = self.state();
        if tick.n != s.tick.n {
            let runs = s.status == Status::Ready && !s.held && cap.fps <= 0.0;
            s.missed += (s.fresh && runs) as u64;
            s.fresh = true;
        }
        s.tick = tick;
        s.cap = cap;
        self.shared.wake.notify_all();
    }

    /// Sets the scene's number variable `name` before its next frame (a cables patch: patch.setVarValue).
    pub fn set_var(&self, name: &str, v: f64) {
        self.set_param(name, serde_json::json!(v));
    }

    /// Sets a control (or a cables patch's variable) before its next frame.
    pub fn set_param(&self, name: &str, v: serde_json::Value) {
        let mut s = self.state();
        s.vars.retain(|(n, _)| n != name);
        s.vars.push((name.to_string(), v));
    }

    /// The values that follow the beat or the sound from its next frame on (all of them).
    pub fn set_follows(&self, beat: &Arc<Beat>, follows: Follows) {
        let mut s = self.state();
        s.follows = follows;
        s.beat = Some(beat.clone());
    }

    /// Its controls (empty while loading).
    pub fn params(&self) -> Vec<Param> {
        self.state().params.clone()
    }

    /// How long the scene's own out animation takes (its variable `outSeconds`), if it has one.
    pub fn out_seconds(&self) -> Option<f64> {
        self.state().out_seconds
    }

    /// Runs from now on with its time starting at 0 (a take of a held source, a hot cut, restart turned off).
    pub fn start(&self) {
        let mut s = self.state();
        s.held = false;
        s.restart_clock = true;
        // its time starts with the next tick, not with one from before
        s.tick = Tick::default();
        s.fresh = false;
        self.shared.wake.notify_all();
    }

    /// The newest frame's texture for ME `reader`, kept until `release` (the ME's frame); the ME's GPU waits for
    /// it to be complete (`g`: the ME's GL). None before the first one.
    pub fn acquire(&self, g: &Gl, reader: usize) -> Option<GLuint> {
        let (i, _) = self.shared.frames.acquire(g, reader)?;
        Some(self.state().textures[i])
    }
    /// ME `reader`'s reads of the acquired frame are issued.
    pub fn release(&self, g: &Gl, reader: usize) {
        self.shared.frames.release(g, reader);
    }

    /// Its frame takes longer than STUCK (it may still end).
    pub fn stuck(&self) -> bool {
        let s = self.state();
        s.status == Status::Ready && s.busy.is_some_and(|t| t.elapsed() > STUCK)
    }

    /// Neither failed nor stuck: a use of the scene can share it (else it is loaded anew).
    pub fn healthy(&self) -> bool {
        !self.failed() && !self.stuck()
    }

    /// Failed to load, or loading / running.
    pub fn failed(&self) -> bool {
        self.error().is_some()
    }
    /// Why it failed.
    pub fn error(&self) -> Option<String> {
        match &self.state().status {
            Status::Failed(e) => Some(e.clone()),
            _ => None,
        }
    }
}

impl Drop for SourceThread {
    fn drop(&mut self) {
        self.state().quit = true;
        self.shared.wake.notify_all();
        if let Some(t) = self.thread.take() {
            let mut o = ORPHANS.lock().unwrap();
            o.retain(|t| !t.is_finished());
            o.push(t);
        }
    }
}

/// Threads of dropped sources, still freeing their GL objects.
static ORPHANS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

/// Waits for the threads of dropped sources (at the end, outside a GL turn).
pub fn join_orphans() {
    join_within(ORPHANS_WAIT);
}

fn join_within(wait: Duration) {
    let all: Vec<_> = ORPHANS.lock().unwrap().drain(..).collect();
    let until = Instant::now() + wait;
    for t in all {
        while !t.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        if t.is_finished() {
            let _ = t.join();
        } else {
            eprintln!("{}: does not end, left behind", t.thread().name().unwrap_or("source"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use laterna_base_gl::{self as gl, OffscreenGlContext};

    /// A frame counts as missed when the next one is due before the thread began it.
    #[test]
    fn counts_missed_frames() {
        let shared = Arc::new(ThreadLink { state: Mutex::new(SourceState::new(false)), wake: Condvar::new(), frames: FrameRing::default() });
        let s = SourceThread { name: "x".into(), scale: RenderScale::default(), shared: shared.clone(), thread: None };
        let tick = |n, cap| s.tick(Tick::frame(n, 50.0), FrameRateCap { fps: cap, ..Default::default() });
        let began = || shared.state.lock().unwrap().fresh = false;
        tick(1, 0.0);
        tick(2, 0.0);
        assert_eq!(s.missed(), 0, "still loading");
        shared.state.lock().unwrap().status = Status::Ready;
        began();
        tick(3, 0.0);
        tick(3, 0.0);
        assert_eq!(s.missed(), 0, "a second ME asks for the same frame");
        tick(4, 0.0);
        assert_eq!(s.missed(), 1);
        began();
        tick(5, 0.0);
        tick(6, 10.0);
        assert_eq!(s.missed(), 1, "capped: it does not render every frame");
    }

    /// A scene that crashes while it runs: the source says so, its last frame stays readable (the MEs show it on),
    /// and its thread ends once it is dropped.
    #[test]
    fn a_crash_keeps_the_last_frame() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let log: Log = Default::default();
        let s = spawn("boom", CRASH, (16, 16), RenderScale::default(), false, &gl, log.clone());
        let t = Instant::now();
        let mut tick = 0;
        while !s.failed() && t.elapsed() < Duration::from_secs(10) {
            tick += 1;
            s.tick(Tick::frame(tick, 50.0), FrameRateCap::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(s.error().as_deref(), Some("crashed: third frame"));
        std::thread::sleep(Duration::from_millis(100));
        assert!(log.lock().unwrap().iter().any(|l| l.contains("boom: crashed: third frame")));
        // two MEs read on, again and again
        for k in 0..6 {
            assert_eq!(read_pixel(&gl, &s, k % 2, (8, 8)), [255, 0, 0, 255]);
        }
        drop(s);
        join_orphans();
    }

    /// A scene whose frame does not end: the source says so, its last frame stays, dropping it does not hold up the
    /// end; and it is fine again once the frame ends.
    #[test]
    fn a_stuck_frame_is_noticed() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        STUCK_GO.store(false, std::sync::atomic::Ordering::Relaxed);
        let s = spawn("stuck", STUCK_AT_3, (16, 16), RenderScale::default(), false, &gl, Default::default());
        let mut n = 0;
        let mut until = |s: &SourceThread, done: &dyn Fn(&SourceThread) -> bool| {
            let t = Instant::now();
            while !done(s) && t.elapsed() < Duration::from_secs(10) {
                n += 1;
                s.tick(Tick::frame(n, 50.0), FrameRateCap::default());
                std::thread::sleep(Duration::from_millis(10));
            }
            t.elapsed()
        };
        let took = until(&s, &|s| s.stuck());
        assert!(s.stuck() && !s.healthy() && !s.failed() && took >= STUCK, "{:?}", took);
        assert!(s.acquire(&gl.gl, 0).is_some(), "its last frame");
        s.release(&gl.gl, 0);
        STUCK_GO.store(true, std::sync::atomic::Ordering::Relaxed);
        until(&s, &|s| s.healthy());
        assert!(s.healthy());
        drop(s);
        join_orphans();

        // one that is still stuck at the end
        STUCK_GO.store(false, std::sync::atomic::Ordering::Relaxed);
        let s = spawn("stuck", STUCK_AT_3, (16, 16), RenderScale::default(), false, &gl, Default::default());
        until(&s, &|s| s.stuck());
        drop(s);
        let t = Instant::now();
        join_within(Duration::from_millis(200));
        assert!(t.elapsed() < Duration::from_secs(2));
        // let it go before the test's context does
        STUCK_GO.store(true, std::sync::atomic::Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));
    }

    /// A held source taken late runs on the show clock from its start: its frames get whole frame periods, whenever
    /// its thread renders them, and the ticks from before the take do not count.
    #[test]
    fn its_time_is_the_show_clocks() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let s = spawn("times", TIMES, (16, 16), RenderScale::default(), true, &gl, Default::default());
        let t0 = Instant::now();
        while s.status() == Status::Loading && t0.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        s.tick(Tick::frame(1000, 50.0), FrameRateCap::default());
        std::thread::sleep(Duration::from_millis(30));
        s.start();
        std::thread::sleep(Duration::from_millis(30));
        for (k, ms) in [12, 31, 18, 25, 14].into_iter().enumerate() {
            // two MEs ask for the same frame
            s.tick(Tick::frame(1004 + k as u64, 50.0), FrameRateCap::default());
            s.tick(Tick::frame(1004 + k as u64, 50.0), FrameRateCap::default());
            std::thread::sleep(Duration::from_millis(ms));
        }
        drop(s);
        join_orphans();
        let times: Vec<i64> = times().iter().map(|t| (t * 1e6).round() as i64).collect();
        assert_eq!(times, [0, 20_000, 40_000, 60_000, 80_000, 100_000]);
    }

    /// At a quarter of the size (with dither): it renders at 8x4 and its output is the full 32x16, filled.
    #[test]
    fn a_scaled_source_fills_its_output() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = OffscreenGlContext::new(32, 16).unwrap();
        let scale = RenderScale { div: 4, dither: true };
        assert_eq!(scale.of(32, 16), (8, 4));
        let s = spawn("red", RED, (32, 16), scale, false, &gl, Default::default());
        wait_ready(&s);
        // red reaches every corner of the full size (opaque, not left black)
        for (x, y) in [(0, 0), (31, 0), (0, 15), (31, 15)] {
            assert_eq!(read_pixel(&gl, &s, 0, (x, y))[3], 255, "alpha at {},{}", x, y);
        }
    }

    /// Capped at 2 a second with a crossfade, ticked 30 times a second: about 2 renders a second, a frame on every
    /// tick all the same.
    #[test]
    fn a_capped_source_renders_less() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let s = spawn("red", RED, (32, 18), RenderScale::default(), false, &gl, Default::default());
        let cap = FrameRateCap { fps: 2.0, blend: true };
        let t = Instant::now();
        let mut tick = 0;
        while s.cost().is_none_or(|_| t.elapsed() < Duration::from_millis(2300)) && t.elapsed() < Duration::from_secs(10) {
            tick += 1;
            s.tick(Tick::frame(tick, 30.0), cap);
            std::thread::sleep(Duration::from_millis(33));
        }
        let c = s.cost().expect("a cost after a second");
        assert!(c.fps > 0.5 && c.fps < 4.0, "renders about twice a second: {:?}", c);
        assert!(s.acquire(&gl.gl, 0).is_some(), "frames for the ME");
        s.release(&gl.gl, 0);
        drop(s);
        join_orphans();
    }

    /// A value set before the scene loaded reaches its first frame; its controls are known once it loaded.
    #[test]
    fn values_reach_the_content() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let s = spawn("red", RED, (16, 16), RenderScale::default(), false, &gl, Default::default());
        s.set_param("amount", serde_json::json!(0.0));
        wait_ready(&s);
        assert_eq!(s.params().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["amount"]);
        assert_eq!(read_pixel(&gl, &s, 0, (8, 8)), [0, 0, 0, 255]);
        drop(s);
        join_orphans();
    }
}
