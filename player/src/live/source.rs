//! A patch on its own thread with its own GL context (in the buses' share group). Loading a patch (JSON, ops,
//! shaders, images, fonts) and rendering a heavy one then stall only this thread: the bus keeps mixing and
//! presenting the program at its pace, with the newest frame each source has.
//!
//! The bus `tick`s its sources once per output frame; a source renders one frame per tick (skipping ticks it is
//! too slow for) into one of three shared textures and publishes it, like the bus does for the UI (`Frames`).
//! The bus reads the newest one (`acquire` .. `release` around its frame): one frame of latency, no waiting.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::gl::{self, GLuint, Headless, ShareGroup};
use crate::mixer::RenderTarget;

use super::bus::{say, Log, SLOTS};

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Loading,
    Ready,
    Failed(String),
}

struct State {
    status: Status,
    /// the bus's frame counter: a new value asks for a frame
    tick: u64,
    quit: bool,
    /// restart at take: render nothing after the first frame until taken
    held: bool,
    /// the patch's time starts again at the next frame (a take, a hot cut)
    restart_clock: bool,
    textures: [GLuint; SLOTS],
    /// per slot: the fence after its frame (the bus's GPU waits for it before reading; no CPU waits)
    fences: [Fence; SLOTS],
    latest: Option<usize>,
    reading: Option<usize>,
    /// the last frame's render time
    ms: f64,
    /// load time
    load_ms: f64,
    /// "unsupported: ..." from the load report
    note: Option<String>,
}

#[derive(Clone, Copy)]
struct Fence(*mut std::ffi::c_void);
// a GL sync object: shared by the share group's contexts
unsafe impl Send for Fence {}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

/// The bus's side of a source.
pub struct Source {
    pub name: String,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// saved in the editor while on air and not reloaded there: reloaded once it is back on PVW
    pub stale: bool,
}

impl Source {
    /// Starts loading `patch` on a new thread (returns at once; see `status`).
    pub fn spawn(name: String, patch: String, group: ShareGroup, size: (i32, i32), held: bool, log: Log, tag: String) -> Result<Source, String> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                status: Status::Loading,
                tick: 0,
                quit: false,
                held,
                restart_clock: false,
                textures: [0; SLOTS],
                fences: [Fence(std::ptr::null_mut()); SLOTS],
                latest: None,
                reading: None,
                ms: 0.0,
                load_ms: 0.0,
                note: None,
            }),
            wake: Condvar::new(),
        });
        let sh = shared.clone();
        let n = name.clone();
        let thread = std::thread::Builder::new()
            .name(format!("source {}", name))
            .spawn(move || {
                if let Err(e) = run(&sh, &n, &patch, group, size, &log, &tag) {
                    sh.state.lock().unwrap().status = Status::Failed(e);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Source { name, shared, thread: Some(thread), stale: false })
    }

    pub fn status(&self) -> Status {
        self.shared.state.lock().unwrap().status.clone()
    }
    pub fn note(&self) -> Option<String> {
        self.shared.state.lock().unwrap().note.clone()
    }
    pub fn load_ms(&self) -> f64 {
        self.shared.state.lock().unwrap().load_ms
    }
    pub fn ms(&self) -> f64 {
        self.shared.state.lock().unwrap().ms
    }
    pub fn held(&self) -> bool {
        self.shared.state.lock().unwrap().held
    }

    /// Asks for the next frame.
    pub fn tick(&self, frame: u64) {
        self.shared.state.lock().unwrap().tick = frame;
        self.shared.wake.notify_all();
    }

    /// Runs from now on with its time starting at 0 (a take of a held source, a hot cut, restart turned off).
    pub fn start(&self) {
        let mut s = self.shared.state.lock().unwrap();
        s.held = false;
        s.restart_clock = true;
        self.shared.wake.notify_all();
    }

    /// The newest frame's texture, kept until `release` (the bus's frame); the bus's GPU waits for it to be
    /// complete (`g`: the bus's GL). None before the first one.
    pub fn acquire(&self, g: &gl::Gl) -> Option<GLuint> {
        let mut s = self.shared.state.lock().unwrap();
        let i = s.latest?;
        s.reading = Some(i);
        let f = s.fences[i].0;
        if !f.is_null() {
            unsafe { (g.WaitSync)(f, 0, gl::TIMEOUT_IGNORED) };
        }
        Some(s.textures[i])
    }
    pub fn release(&self) {
        self.shared.state.lock().unwrap().reading = None;
    }

    /// Ends the thread without waiting for it: it frees its GL objects; join the handle later (`Retired`).
    pub fn retire(mut self) -> Option<std::thread::JoinHandle<()>> {
        self.shared.state.lock().unwrap().quit = true;
        self.shared.wake.notify_all();
        self.thread.take()
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().quit = true;
        self.shared.wake.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Threads of replaced sources, still freeing their GL objects.
#[derive(Default)]
pub struct Retired(Vec<std::thread::JoinHandle<()>>);

impl Retired {
    pub fn add(&mut self, s: Source) {
        if let Some(t) = s.retire() {
            self.0.push(t);
        }
    }
    /// Forgets the finished ones.
    pub fn reap(&mut self) {
        self.0.retain(|t| !t.is_finished());
    }
    pub fn join_all(&mut self) {
        for t in self.0.drain(..) {
            let _ = t.join();
        }
    }
}

fn run(sh: &Shared, name: &str, patch: &str, group: ShareGroup, (w, h): (i32, i32), log: &Log, tag: &str) -> Result<(), String> {
    let t0 = Instant::now();
    let guard = gl::serial();
    let ctx = Headless::new_shared(&group, w, h)?;
    let res = load(&ctx, patch, w, h);
    let (mut engine, report, work, slots) = match res {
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
    let note = (!report.unsupported.is_empty()).then(|| format!("unsupported: {}", report.unsupported.join(", ")));
    say(log, format!("{}loaded {} ({:.0} ms){}", tag, name, load_ms, note.as_ref().map(|n| format!(", {}", n)).unwrap_or_default()));

    let mut start = Instant::now();
    let mut logged = 0;
    let mut first = true;
    let mut last_tick = 0;
    loop {
        // the first frame at once (also when held), then one per tick
        if !first {
            let mut s = sh.state.lock().unwrap();
            loop {
                if s.quit {
                    break;
                }
                if s.restart_clock {
                    s.restart_clock = false;
                    start = Instant::now();
                }
                if s.tick != last_tick && !s.held {
                    break;
                }
                s = sh.wake.wait_timeout(s, Duration::from_millis(200)).unwrap().0;
            }
            if s.quit {
                break;
            }
            last_tick = s.tick;
        }
        let (slot, old_fence) = {
            let s = sh.state.lock().unwrap();
            let slot = (0..SLOTS).find(|i| Some(*i) != s.latest && Some(*i) != s.reading).unwrap_or(0);
            (slot, s.fences[slot].0)
        };
        let turn = ctx.turn();
        let fence;
        let t = Instant::now();
        engine.loading = false;
        engine.fps_limit_slack_ms = 1.0;
        engine.frame(crate::CLOCK_BASE + start.elapsed().as_secs_f64());
        let g = &ctx.gl;
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, work.fbo);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, slots[slot].fbo);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, work.fbo);
            // the bus's context reads the texture once this fence is passed (its GPU waits, nobody's CPU)
            if !old_fence.is_null() {
                (g.DeleteSync)(old_fence);
            }
            fence = (g.FenceSync)(gl::SYNC_GPU_COMMANDS_COMPLETE, 0);
            (g.Flush)();
        }
        drop(turn);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if engine.log.len() > logged {
            for l in &engine.log[logged..] {
                say(log, format!("{}{}: {}", tag, name, l));
            }
            logged = engine.log.len();
        }
        let mut s = sh.state.lock().unwrap();
        s.fences[slot] = Fence(fence);
        s.latest = Some(slot);
        s.ms = ms;
        if first {
            first = false;
            s.textures = [0, 1, 2].map(|i| slots[i].texture);
            s.load_ms = load_ms;
            s.note = note.clone();
            s.status = Status::Ready;
            if s.restart_clock {
                s.restart_clock = false;
            }
            start = Instant::now();
        }
    }

    // free what this source made (textures are shared: they would outlive the context)
    let turn = ctx.turn();
    if turn.is_none() {
        ctx.make_current_surfaceless();
    }
    drop(engine);
    for f in sh.state.lock().unwrap().fences {
        if !f.0.is_null() {
            unsafe { (ctx.gl.DeleteSync)(f.0) };
        }
    }
    work.delete(&ctx.gl);
    for s in slots {
        s.delete(&ctx.gl);
    }
    ctx.destroy();
    drop(turn);
    Ok(())
}

type Loaded = (crate::engine::Engine, crate::engine::LoadReport, RenderTarget, Vec<RenderTarget>);

fn load(ctx: &Headless, patch: &str, w: i32, h: i32) -> Result<Loaded, String> {
    let (mut engine, report) = crate::load_patch(ctx, patch, None)?;
    let work = RenderTarget::new(&ctx.gl, w, h)?;
    engine.cgl.target_fbo = work.fbo;
    let mut slots = vec![];
    for _ in 0..SLOTS {
        slots.push(RenderTarget::new(&ctx.gl, w, h)?);
    }
    Ok((engine, report, work, slots))
}
