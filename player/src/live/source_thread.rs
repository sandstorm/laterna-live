//! A source: what renders a scene (a column of the grid), on its own thread (`SourceThread`) with its own GL context (in the MEs'
//! share group). Loading a patch (JSON, ops,
//! shaders, images, fonts) and rendering a heavy one then stall only this thread: the ME keeps mixing and
//! presenting the program at its pace, with the newest frame each source has.
//!
//! The MEs `tick` their sources with the show clock's tick; a source renders one frame per tick (skipping ticks
//! it is too slow for), however many MEs use it (pool.rs shares one source between MEs of the same size), into
//! one of four shared textures and publishes it (slots.rs: GPU fences, no CPU waits), like the ME does for the
//! UI. Each ME reads the newest one (`acquire` .. `release` around its frame, as its own reader): one frame of
//! latency, no waiting.
//!
//! A patch can be capped (pool.rs, set per patch on the web page): it renders at most `fps` frames a second,
//! e.g. a slow background at 2. Between its renders it either holds the last frame or, with `blend`, crossfades
//! from the previous render to the newest over the interval (one interval behind, smooth for slow pictures): a
//! cheap blend per tick instead of the whole patch. Each second the source sums up its cost (CPU ms per frame,
//! frames rendered) for the page.
//!
//! A patch that crashes (a panic in an op) takes only itself down: its status is Failed, its last frame stays for
//! the MEs that show it, and loading the patch again makes a new source. Not caught: a stack overflow, a crash in
//! the GL driver or FFmpeg.
//!
//! A patch that hangs: endless triggers end in a crash (`Content::set_live`), counts and sizes from ports are capped
//! (`Engine::limit`). A thread stuck anywhere else (a video, the GL driver) cannot be ended: `stuck` says so, its last
//! frame stays, and cueing the patch again loads a new copy. With serialized GL it can hold the GL turn, and then all
//! MEs wait for it.
//!
//! Dropping the last handle ends the thread without waiting for it (it frees its GL objects and needs GL turns
//! for that); `join_orphans` waits for those at the end (not for a stuck one).

use laterna_content::{Content, Param};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, GLuint, Context, ShareGroup};
use laterna_core::mixer::Mixer;
use laterna_base_gl::RenderTarget;
use crate::timing::CostMeter;
use laterna_algo_frametime::Cost;

use super::beat::{Follow, Beat};
use super::me::{say, Log};
use super::clock::Tick;
use super::slots::{Slots, SLOTS};

/// How often a patch renders.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct FrameRateCap {
    /// at most this many frames a second (0: every tick)
    pub fps: f32,
    /// crossfade between renders (else hold the last one)
    pub blend: bool,
}

/// At what size a patch renders: the ME's size divided by `div` (1, 2, 4), scaled up again into the source's
/// output, with a fine noise against banding (`dither`) or plain bilinear.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RenderScale {
    pub div: u8,
    pub dither: bool,
}

impl Default for RenderScale {
    fn default() -> RenderScale {
        RenderScale { div: 1, dither: false }
    }
}

impl RenderScale {
    /// The render size for an output of `w` x `h`.
    pub fn of(self, w: i32, h: i32) -> (i32, i32) {
        let d = self.div.max(1) as i32;
        ((w / d).max(1), (h / d).max(1))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Loading,
    Ready,
    /// did not load, or crashed later (then its last frame is still there)
    Failed(String),
}

/// The stack of a source's thread: triggers recurse one level per op of a chain, so a long patch needs more than a
/// thread's default 2 MB (the main thread, where `render` runs, has 8). Only what is used takes memory.
const STACK: usize = 16 << 20;

/// Runs `f`; a panic in it is an error with the panic's message (the panic hook has printed where).
pub(super) fn catch<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| {
        let text = p.downcast_ref::<String>().map(String::as_str).or(p.downcast_ref::<&str>().copied());
        format!("crashed: {}", text.unwrap_or("unknown panic"))
    })
}

/// What this thread has computed so far, ms (waiting does not count).
fn thread_cpu_ms() -> f64 {
    let mut t: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1000.0 + t.tv_nsec as f64 / 1e6
}

/// name -> what it follows
pub type Follows = Arc<Vec<(String, Follow)>>;

/// A frame that takes longer than this is stuck.
const STUCK: Duration = Duration::from_secs(3);

/// How long the end waits for the threads of dropped sources.
const ORPHANS_WAIT: Duration = Duration::from_secs(10);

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
    /// the patch's time starts again at the next frame (a take, a hot cut)
    restart_clock: bool,
    textures: [GLuint; SLOTS],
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
    /// the patch's out animation: the number variable `outSeconds` it sets (as of its last frame)
    out_seconds: Option<f64>,
    /// frames it did not get to: the next one was due while it had not begun (not counted for a capped patch, which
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
        textures: [0; SLOTS],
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
    frames: Slots,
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
    /// Starts loading `patch` on a new thread (returns at once; see `status`).
    pub fn spawn(name: String, patch: String, group: ShareGroup, size: (i32, i32), scale: RenderScale, held: bool, log: Log, tag: String) -> Result<SourceThread, String> {
        let shared = Arc::new(ThreadLink {
            state: Mutex::new(SourceState::new(held)),
            wake: Condvar::new(),
            frames: Slots::default(),
        });
        let sh = shared.clone();
        let n = name.clone();
        let thread = std::thread::Builder::new()
            .name(format!("source {}", name))
            .stack_size(STACK)
            .spawn(move || {
                let r = catch(|| run(&sh, &n, &patch, group, size, scale, &log, &tag));
                if let Err(e) = r.and_then(|r| r) {
                    sh.state.lock().unwrap_or_else(|e| e.into_inner()).status = Status::Failed(e);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(SourceThread { name, scale, shared, thread: Some(thread) })
    }

    pub fn status(&self) -> Status {
        self.shared.state.lock().unwrap().status.clone()
    }
    pub fn load_note(&self) -> Option<String> {
        self.shared.state.lock().unwrap().load_note.clone()
    }
    pub fn load_ms(&self) -> f64 {
        self.shared.state.lock().unwrap().load_ms
    }
    pub fn ms(&self) -> f64 {
        self.shared.state.lock().unwrap().ms
    }
    /// Frames it did not get to, since it was loaded.
    pub fn missed(&self) -> u64 {
        self.shared.state.lock().unwrap().missed
    }
    /// The last second's cost (None in the first second).
    pub fn cost(&self) -> Option<Cost> {
        self.shared.state.lock().unwrap().cost
    }
    pub fn held(&self) -> bool {
        self.shared.state.lock().unwrap().held
    }

    /// Asks for the next frame (`cap`: how often the patch renders).
    pub fn tick(&self, tick: Tick, cap: FrameRateCap) {
        let mut s = self.shared.state.lock().unwrap();
        if tick.n != s.tick.n {
            let runs = s.status == Status::Ready && !s.held && cap.fps <= 0.0;
            s.missed += (s.fresh && runs) as u64;
            s.fresh = true;
        }
        s.tick = tick;
        s.cap = cap;
        self.shared.wake.notify_all();
    }

    /// Runs from now on with its time starting at 0 (a take of a held source, a hot cut, restart turned off).
    /// Sets the patch's number variable `name` before its next frame (patch.setVarValue).
    pub fn set_var(&self, name: &str, v: f64) {
        self.set_param(name, serde_json::json!(v));
    }

    /// Sets a control (or a cables patch's variable) before its next frame.
    pub fn set_param(&self, name: &str, v: serde_json::Value) {
        let mut s = self.shared.state.lock().unwrap();
        s.vars.retain(|(n, _)| n != name);
        s.vars.push((name.to_string(), v));
    }

    /// The values that follow the beat or the sound from its next frame on (all of them).
    pub fn set_follows(&self, beat: &Arc<Beat>, follows: Follows) {
        let mut s = self.shared.state.lock().unwrap();
        s.follows = follows;
        s.beat = Some(beat.clone());
    }

    /// Its controls (empty while loading).
    pub fn params(&self) -> Vec<Param> {
        self.shared.state.lock().unwrap().params.clone()
    }

    /// How long the patch's own out animation takes (its variable `outSeconds`), if it has one.
    pub fn out_seconds(&self) -> Option<f64> {
        self.shared.state.lock().unwrap().out_seconds
    }

    pub fn start(&self) {
        let mut s = self.shared.state.lock().unwrap();
        s.held = false;
        s.restart_clock = true;
        // its time starts with the next tick, not with one from before
        s.tick = Tick::default();
        s.fresh = false;
        self.shared.wake.notify_all();
    }

    /// The newest frame's texture for ME `reader`, kept until `release` (the ME's frame); the ME's GPU waits for
    /// it to be complete (`g`: the ME's GL). None before the first one.
    pub fn acquire(&self, g: &gl::Gl, reader: usize) -> Option<GLuint> {
        let (i, _) = self.shared.frames.acquire(g, reader)?;
        Some(self.shared.state.lock().unwrap().textures[i])
    }
    /// ME `reader`'s reads of the acquired frame are issued.
    pub fn release(&self, g: &gl::Gl, reader: usize) {
        self.shared.frames.release(g, reader);
    }

    /// Its frame takes longer than STUCK (it may still end).
    pub fn stuck(&self) -> bool {
        let s = self.shared.state.lock().unwrap();
        s.status == Status::Ready && s.busy.is_some_and(|t| t.elapsed() > STUCK)
    }

    /// Neither failed nor stuck: a use of the patch can share it (else it is loaded anew).
    pub fn healthy(&self) -> bool {
        !self.failed() && !self.stuck()
    }

    /// Failed to load, or loading / running.
    pub fn failed(&self) -> bool {
        self.error().is_some()
    }
    /// Why it failed.
    pub fn error(&self) -> Option<String> {
        match &self.shared.state.lock().unwrap().status {
            Status::Failed(e) => Some(e.clone()),
            _ => None,
        }
    }
}

impl Drop for SourceThread {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().quit = true;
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

#[allow(clippy::too_many_arguments)]
/// Every patch's first control: how strongly the beat and the sound move it, both the values that follow them and what the
/// patch hears itself (0..2, 1: as it is).
pub const AUDIO: &str = "@audio";

fn run(sh: &ThreadLink, name: &str, patch: &str, group: ShareGroup, (w, h): (i32, i32), scale: RenderScale, log: &Log, tag: &str) -> Result<(), String> {
    let t0 = Instant::now();
    let guard = gl::serial();
    // the patch renders at (rw, rh); its slots (what the MEs read) are at the full size
    let (rw, rh) = scale.of(w, h);
    let scaled = (rw, rh) != (w, h);
    let ctx = Context::new_shared(&group, rw, rh)?;
    let res = catch(|| load(&ctx, patch, (rw, rh), (w, h))).and_then(|r| r);
    let (mut content, work, slots) = match res {
        Ok(v) => v,
        Err(e) => {
            ctx.destroy();
            return Err(e);
        }
    };
    if guard.is_some() {
        // serialized GL: the context is current only during a turn
        ctx.release_current();
    }
    drop(guard);
    let load_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let note = content.note();
    sh.state.lock().unwrap().params = content.params();
    say(log, format!("{}loaded {} ({:.0} ms){}", tag, name, load_ms, note.as_ref().map(|n| format!(", {}", n)).unwrap_or_default()));

    // the patch's time is the show clock's since `start`; to be set: its next frame is one step after its first
    let mut start = 0.0;
    let mut restart = true;
    let mut first = true;
    let mut tick = Tick::default();
    let mut cap = FrameRateCap::default();
    let mut meter = CostMeter::default();
    // with a capped blend: the previous and the newest render (at the render size); scaled: their blend before it
    // is scaled up
    let mut blend: Option<(RenderTarget, RenderTarget)> = None;
    let mut mid: Option<RenderTarget> = None;
    let mut mixer: Option<Mixer> = None;
    let mut gpu = crate::gpu_timer::GpuTimers::new(&ctx, 1);
    let mut gpu_out = [None];
    // the tick it rendered last (a capped one does not render every tick)
    let mut rendered: Option<f64> = None;
    // values set before it loaded apply from its first frame
    let mut vars: Vec<(String, serde_json::Value)> = std::mem::take(&mut sh.state.lock().unwrap().vars);
    let (mut follows, beat) = {
        let s = sh.state.lock().unwrap();
        (s.follows.clone(), s.beat.clone())
    };
    // how strongly the beat and the sound move it (`AUDIO`)
    let mut level = 1.0;
    // the beat's time minus the show clock's (which is even; the moment a frame gets to render is not)
    let mut ahead: Option<f64> = None;
    // why it stopped rendering, if it did not end because nobody needs it any more
    let mut failed: Option<String> = None;
    loop {
        // the first frame at once (also when held), then one per tick
        if !first {
            let mut s = sh.state.lock().unwrap();
            loop {
                if s.quit {
                    break;
                }
                restart |= std::mem::take(&mut s.restart_clock);
                if s.fresh && !s.held {
                    break;
                }
                s = sh.wake.wait_timeout(s, Duration::from_millis(200)).unwrap().0;
            }
            if s.quit {
                break;
            }
            s.fresh = false;
            tick = s.tick;
            if std::mem::take(&mut restart) {
                start = tick.time - tick.step;
                // a capped patch shows its start at once
                rendered = None;
            }
            cap = s.cap;
            vars.append(&mut s.vars);
            follows = s.follows.clone();
        }
        // capped: render once the interval is over (a little early rather than a tick late)
        let interval = if cap.fps > 0.0 { 1.0 / cap.fps as f64 } else { 0.0 };
        let since = rendered.map_or(f64::MAX, |r| tick.time - r);
        let due = first || since >= interval * 0.95;
        if !due && !cap.blend {
            continue;
        }
        let t_turn = Instant::now();
        let turn = ctx.turn();
        let turn_ms = t_turn.elapsed().as_secs_f32() * 1000.0;
        let g = &ctx.gl;
        // every slot being read (MEs behind): skip this tick
        let Some(slot) = sh.frames.begin_write(g) else { continue };
        let t = Instant::now();
        let cpu = thread_cpu_ms();
        sh.state.lock().unwrap().busy = Some(t);
        if let Some(gt) = gpu.as_mut() {
            gt.poll(g, &mut gpu_out);
            if let Some(ms) = gpu_out[0] {
                meter.add_gpu(ms);
            }
            if due {
                gt.begin(0);
            }
        }
        if due {
            let time = if first { 0.0 } else { (tick.time - start).max(0.0) };
            vars.retain(|(n, v)| {
                if n == AUDIO {
                    level = v.as_f64().unwrap_or(1.0);
                    laterna_base_media::audio::set_level(level as f32);
                }
                n != AUDIO
            });
            if let Some(b) = beat.as_ref().filter(|_| !follows.is_empty()) {
                let d = b.time() - tick.time;
                let a = ahead.map_or(d, |a| if (d - a).abs() > 0.2 { d } else { a + 0.05 * (d - a) });
                ahead = Some(a);
                let now = b.now(tick.time + a);
                vars.extend(follows.iter().map(|(n, a)| (n.clone(), a.value(n, &now, level))));
            }
            let r = catch(|| {
                for (n, v) in vars.drain(..) {
                    content.set_param(&n, &v);
                }
                content.frame(time, work.fbo);
            });
            if let Err(e) = r {
                failed = Some(e);
                break;
            }
            rendered = Some(tick.time);
        }
        // a copy at the render size
        let blit = |from: GLuint, to: GLuint| unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, rw, rh, 0, 0, rw, rh, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
        };
        if (scaled || cap.blend) && mixer.is_none() {
            match Mixer::new(g) {
                Ok(m) => mixer = Some(m),
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        let seed = (tick.n % 997) as f32 * 0.618;
        if cap.blend && cap.fps > 0.0 {
            if blend.is_none() {
                match RenderTarget::new(g, rw, rh).and_then(|a| Ok((a, RenderTarget::new(g, rw, rh)?))) {
                    Ok(b) => blend = Some(b),
                    Err(e) => {
                        failed = Some(e);
                        break;
                    }
                }
            }
            let (prev, cur) = blend.as_mut().unwrap();
            if due {
                // the newest becomes the previous one; the very first render is both
                std::mem::swap(prev, cur);
                blit(work.fbo, cur.fbo);
                if first {
                    blit(work.fbo, prev.fbo);
                }
            }
            let k = (rendered.map_or(0.0, |r| tick.time - r) / interval).clamp(0.0, 1.0) as f32;
            let mx = mixer.as_ref().unwrap();
            let pair = [(prev.texture, 1.0 - k), (cur.texture, k)];
            if scaled {
                if mid.is_none() {
                    match RenderTarget::new(g, rw, rh) {
                        Ok(m) => mid = Some(m),
                        Err(e) => {
                            failed = Some(e);
                            break;
                        }
                    }
                }
                let m = mid.as_ref().unwrap();
                mx.weighted_sum(g, m.fbo, rw, rh, &pair);
                mx.upscale(g, slots[slot].fbo, w, h, m.texture, scale.dither, seed);
            } else {
                mx.weighted_sum(g, slots[slot].fbo, w, h, &pair);
            }
        } else {
            if let Some((a, b)) = blend.take() {
                a.delete(g);
                b.delete(g);
            }
            if scaled {
                mixer.as_ref().unwrap().upscale(g, slots[slot].fbo, w, h, work.texture, scale.dither, seed);
            } else {
                blit(work.fbo, slots[slot].fbo);
            }
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, work.fbo) };
        if let Some(gt) = gpu.as_mut() {
            gt.end(0);
        }
        if first {
            // before the ME can see the slot
            sh.state.lock().unwrap().textures = std::array::from_fn(|i| slots[i].texture);
        }
        sh.frames.publish(g, slot, false);
        drop(turn);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let cpu_end = thread_cpu_ms();
        for l in content.take_log() {
            say(log, format!("{}{}: {}", tag, name, l));
        }
        if due {
            meter.add(ms as f32, (cpu_end - cpu) as f32, turn_ms);
        }
        let out = content.number("outSeconds").filter(|n| *n > 0.0);
        let mut s = sh.state.lock().unwrap();
        s.busy = None;
        s.out_seconds = out;
        if due {
            s.ms = ms;
        }
        if let Some(c) = meter.window() {
            s.cost = Some(c);
        }
        if first {
            first = false;
            s.load_ms = load_ms;
            s.load_note = note.clone();
            s.status = Status::Ready;
        }
    }

    // it failed: the MEs may still show its last frame, so its slots stay until the last one lets go of it; what
    // the patch itself holds is freed now
    let mut content = Some(content);
    if let Some(e) = failed {
        sh.state.lock().unwrap().status = Status::Failed(e.clone());
        if !first {
            say(log, format!("{}{}: {} (its last frame stays; cue it again for a new copy)", tag, name, e));
        }
        {
            let _turn = ctx.turn();
            let _ = catch(|| drop(content.take()));
        }
        let mut s = sh.state.lock().unwrap();
        while !s.quit {
            s = sh.wake.wait(s).unwrap();
        }
    }

    // free what this source made (textures are shared: they would outlive the context)
    let turn = ctx.turn();
    if turn.is_none() {
        ctx.make_current_surfaceless();
    }
    drop(content);
    if let Some(gt) = gpu.as_mut() {
        gt.delete();
    }
    sh.frames.delete(&ctx.gl);
    work.delete(&ctx.gl);
    if let Some((a, b)) = blend.take() {
        a.delete(&ctx.gl);
        b.delete(&ctx.gl);
    }
    if let Some(m) = mid.take() {
        m.delete(&ctx.gl);
    }
    if let Some(m) = mixer.take() {
        m.delete(&ctx.gl);
    }
    for s in slots {
        s.delete(&ctx.gl);
    }
    ctx.destroy();
    drop(turn);
    Ok(())
}

/// Tests: a "patch" that renders red and crashes in its third frame.
#[cfg(test)]
pub const CRASH_TEST: &str = "crash-test";

#[cfg(test)]
struct CrashTest(laterna_base_gl::Gl, u32);

#[cfg(test)]
impl Content for CrashTest {
    fn frame(&mut self, _time: f64, fbo: GLuint) {
        self.1 += 1;
        assert!(self.1 < 3, "third frame");
        unsafe {
            (self.0.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (self.0.ClearColor)(1.0, 0.0, 0.0, 1.0);
            (self.0.Clear)(gl::COLOR_BUFFER_BIT);
        }
    }
}

/// Tests: a "patch" that notes the time of every frame.
#[cfg(test)]
pub const TIMES_TEST: &str = "times-test";
#[cfg(test)]
static TIMES: Mutex<Vec<f64>> = Mutex::new(Vec::new());
#[cfg(test)]
struct TimesTest;

#[cfg(test)]
impl Content for TimesTest {
    fn frame(&mut self, time: f64, _fbo: GLuint) {
        TIMES.lock().unwrap().push(time);
    }
}

/// Tests: a "patch" whose third frame takes until STUCK_GO is set.
#[cfg(test)]
pub const STUCK_TEST: &str = "stuck-test";
#[cfg(test)]
pub static STUCK_GO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
struct StuckTest(u32);

#[cfg(test)]
impl Content for StuckTest {
    fn frame(&mut self, _time: f64, _fbo: GLuint) {
        self.0 += 1;
        while self.0 == 3 && !STUCK_GO.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

type Loaded = (Box<dyn Content>, RenderTarget, Vec<RenderTarget>);

pub use crate::content_kinds::{content_file, open, stamp, Kind};

/// The content with its work target at the render size, the slots at the output size.
fn load(ctx: &Context, file: &str, (rw, rh): (i32, i32), (w, h): (i32, i32)) -> Result<Loaded, String> {
    #[cfg(test)]
    let mut content: Box<dyn Content> = match file {
        CRASH_TEST => Box::new(CrashTest(ctx.gl, 0)),
        TIMES_TEST => Box::new(TimesTest),
        STUCK_TEST => Box::new(StuckTest(0)),
        _ => open(ctx, file)?,
    };
    #[cfg(not(test))]
    let mut content = open(ctx, file)?;
    content.set_live();
    let work = RenderTarget::new(&ctx.gl, rw, rh)?;
    let mut slots = vec![];
    for _ in 0..SLOTS {
        slots.push(RenderTarget::new(&ctx.gl, w, h)?);
    }
    Ok((content, work, slots))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_is_not_computing() {
        let t = thread_cpu_ms();
        std::thread::sleep(Duration::from_millis(50));
        assert!(thread_cpu_ms() - t < 20.0);
        let (from, t) = (thread_cpu_ms(), Instant::now());
        while thread_cpu_ms() - from < 5.0 {
            assert!(t.elapsed() < Duration::from_secs(10));
        }
    }

    /// A frame counts as missed when the next one is due before the thread began it.
    #[test]
    fn counts_missed_frames() {
        let shared = Arc::new(ThreadLink { state: Mutex::new(SourceState::new(false)), wake: Condvar::new(), frames: Slots::default() });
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

    /// A patch that crashes while it runs: the source says so, its last frame stays readable (the MEs show it on),
    /// and its thread ends once it is dropped.
    #[test]
    fn a_crash_keeps_the_last_frame() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = Context::new(16, 16).unwrap();
        let log: Log = Default::default();
        let s = SourceThread::spawn("boom".into(), CRASH_TEST.into(), gl.share_group(), (16, 16), RenderScale::default(), false, log.clone(), String::new()).unwrap();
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
            let g = &gl.gl;
            let tex = s.acquire(g, k % 2).expect("its last frame");
            let mut px = [0u8; 4];
            unsafe {
                let mut fbo = 0;
                (g.GenFramebuffers)(1, &mut fbo);
                (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
                (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
                (g.ReadPixels)(8, 8, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
                (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
                (g.DeleteFramebuffers)(1, &fbo);
            }
            s.release(g, k % 2);
            assert_eq!(px, [255, 0, 0, 255]);
        }
        drop(s);
        join_orphans();
    }

    /// A patch whose frame does not end: the source says so, its last frame stays, dropping it does not hold up the
    /// end; and it is fine again once the frame ends.
    #[test]
    fn a_stuck_frame_is_noticed() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = Context::new(16, 16).unwrap();
        STUCK_GO.store(false, std::sync::atomic::Ordering::Relaxed);
        let s = SourceThread::spawn("stuck".into(), STUCK_TEST.into(), gl.share_group(), (16, 16), RenderScale::default(), false, Default::default(), String::new()).unwrap();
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
        let s = SourceThread::spawn("stuck".into(), STUCK_TEST.into(), gl.share_group(), (16, 16), RenderScale::default(), false, Default::default(), String::new()).unwrap();
        until(&s, &|s| s.stuck());
        drop(s);
        let t = Instant::now();
        join_within(Duration::from_millis(200));
        assert!(t.elapsed() < Duration::from_secs(2));
        // let it go before the test's context does
        STUCK_GO.store(true, std::sync::atomic::Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));
    }

    /// Sources come and go (restart on take makes a new one per take): nothing of them stays in the share group, also
    /// not of one that renders smaller (a mixer scales it up), one that crashed, or one that does not load.
    #[test]
    fn dropped_sources_free_their_gl_objects() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cn-source-leak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = |a: &str, p: &str, b: &str, q: &str| serde_json::json!({"objOut": a, "portOut": p, "objIn": b, "portIn": q});
        let patch = serde_json::json!({"ops": [
            {"id": "loop", "objName": "Ops.Gl.MainLoop_v2", "portsOut": [{"name": "trigger", "links": [link("loop", "trigger", "text", "Render"), link("loop", "trigger", "mat", "Render")]}]},
            {"id": "text", "objName": "Ops.Gl.Meshes.TextMesh_v2", "portsIn": [{"name": "Text", "value": "take"}]},
            {"id": "mat", "objName": "Ops.Gl.Shader.BasicMaterial_v3", "portsOut": [{"name": "Next", "links": [link("mat", "Next", "rect", "render")]}]},
            {"id": "rect", "objName": "Ops.Graphics.Meshes.Rectangle_v4"}
        ]});
        let file = dir.join("patch.json");
        std::fs::write(&file, patch.to_string()).unwrap();
        let file = file.to_string_lossy().into_owned();
        let gl = Context::new(16, 16).unwrap();
        let before = gl.gl.live_objects();
        let mut during = before;
        for k in 0..12 {
            let (patch, scale) = match k % 4 {
                0 | 1 => (file.as_str(), RenderScale::default()),
                2 => (file.as_str(), RenderScale { div: 2, dither: false }),
                _ if k < 8 => (CRASH_TEST, RenderScale::default()),
                _ => ("/no/such/patch.json", RenderScale::default()),
            };
            let s = SourceThread::spawn("leak".into(), patch.into(), gl.share_group(), (64, 36), scale, false, Default::default(), String::new()).unwrap();
            for t in 1..6 {
                s.tick(Tick::frame(t, 50.0), FrameRateCap::default());
                std::thread::sleep(Duration::from_millis(20));
            }
            let t = Instant::now();
            while s.status() == Status::Loading && t.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(5));
            }
            if k == 0 {
                assert_eq!(s.status(), Status::Ready);
                during = gl.gl.live_objects();
            }
            drop(s);
            join_orphans();
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(during[0] > before[0] && during[1] > before[1] && during[2] > before[2], "they do make some: {:?} {:?}", before, during);
        assert_eq!(gl.gl.live_objects(), before, "programs, buffers, textures (with one source: {:?})", during);
    }

    /// A held source taken late runs on the show clock from its start: its frames get whole frame periods, whenever
    /// its thread renders them, and the ticks from before the take do not count.
    #[test]
    fn its_time_is_the_show_clocks() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let gl = Context::new(16, 16).unwrap();
        let s = SourceThread::spawn("times".into(), TIMES_TEST.into(), gl.share_group(), (16, 16), RenderScale::default(), true, Default::default(), String::new()).unwrap();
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
        let times: Vec<i64> = std::mem::take(&mut *TIMES.lock().unwrap()).iter().map(|t| (t * 1e6).round() as i64).collect();
        assert_eq!(times, [0, 20_000, 40_000, 60_000, 80_000, 100_000]);
    }

    /// The example shaders in shows/shaders load and render.
    #[test]
    fn example_shaders_compile() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = Context::new(32, 18).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/shaders");
        let mut n = 0;
        for d in std::fs::read_dir(&root).unwrap().flatten() {
            let Some(file) = content_file(&d.path()) else { continue };
            let mut c = open(&ctx, &file.to_string_lossy()).unwrap_or_else(|e| panic!("{}: {}", file.display(), e));
            c.frame(1.0, ctx.fbo);
            assert!(c.take_log().is_empty(), "{}", file.display());
            n += 1;
        }
        assert_eq!(n, 2);
    }

    /// A folder with an ISF shader is a source: its inputs are its params, a value set reaches its picture.
    #[test]
    fn an_isf_folder_is_a_source() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("cn-isf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("red.fs"), "/*{\"ISFVSN\": \"2\", \"INPUTS\": [{\"NAME\": \"amount\", \"TYPE\": \"float\", \"DEFAULT\": 0.0}]}*/\nvoid main() { gl_FragColor = vec4(amount, 0.0, 0.0, 1.0); }").unwrap();
        let file = content_file(&dir).unwrap();
        assert_eq!(Kind::of(&file), Kind::Isf);
        let gl = Context::new(16, 16).unwrap();
        let s = SourceThread::spawn("red".into(), file.to_string_lossy().into_owned(), gl.share_group(), (16, 16), RenderScale::default(), false, Default::default(), String::new()).unwrap();
        s.set_param("amount", serde_json::json!(1.0));
        let t = Instant::now();
        while s.status() != Status::Ready && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(s.status(), Status::Ready, "{:?}", s.load_note());
        assert_eq!(s.params().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["amount"]);
        let g = &gl.gl;
        let tex = s.acquire(g, 0).expect("a frame");
        let px = unsafe {
            let mut fbo = 0;
            (g.GenFramebuffers)(1, &mut fbo);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
            let mut px = [0u8; 4];
            (g.ReadPixels)(8, 8, 1, 1, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
            (g.DeleteFramebuffers)(1, &fbo);
            px
        };
        s.release(g, 0);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(px, [255, 0, 0, 255]);
    }

    /// At a quarter of the size (with dither): it renders at 8x4 and its output is the full 32x16, filled.
    #[test]
    fn a_scaled_source_fills_its_output() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let patch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/bauchbinde/video/01-bg-gradient/patch.json");
        let gl = Context::new(32, 16).unwrap();
        let scale = RenderScale { div: 4, dither: true };
        assert_eq!(scale.of(32, 16), (8, 4));
        let s = SourceThread::spawn("bg".into(), patch.to_string_lossy().into_owned(), gl.share_group(), (32, 16), scale, false, Default::default(), String::new()).unwrap();
        let t = Instant::now();
        while s.status() != Status::Ready && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(s.status(), Status::Ready);
        let g = &gl.gl;
        let tex = s.acquire(g, 0).expect("a frame");
        let px = unsafe {
            let mut fbo = 0;
            (g.GenFramebuffers)(1, &mut fbo);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
            (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
            let mut px = vec![0u8; 32 * 16 * 4];
            (g.ReadPixels)(0, 0, 32, 16, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
            (g.DeleteFramebuffers)(1, &fbo);
            px
        };
        s.release(g, 0);
        // the gradient reaches every corner of the full size (opaque, not left black)
        for (x, y) in [(0, 0), (31, 0), (0, 15), (31, 15)] {
            assert_eq!(px[(y * 32 + x) * 4 + 3], 255, "alpha at {},{}", x, y);
        }
    }

    /// Capped at 2 a second with a crossfade, ticked 30 times a second: about 2 renders a second, a frame on every
    /// tick all the same.
    #[test]
    fn a_capped_source_renders_less() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let patch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/bauchbinde/video/01-bg-gradient/patch.json");
        let gl = Context::new(16, 16).unwrap();
        let s = SourceThread::spawn("bg".into(), patch.to_string_lossy().into_owned(), gl.share_group(), (32, 18), RenderScale::default(), false, Default::default(), String::new()).unwrap();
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
}
