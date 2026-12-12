//! A patch on its own thread with its own GL context (in the buses' share group). Loading a patch (JSON, ops,
//! shaders, images, fonts) and rendering a heavy one then stall only this thread: the bus keeps mixing and
//! presenting the program at its pace, with the newest frame each source has.
//!
//! The MEs `tick` their sources with the show clock's tick; a source renders one frame per tick (skipping ticks
//! it is too slow for), however many MEs use it (pool.rs shares one source between MEs of the same size), into
//! one of four shared textures and publishes it (slots.rs: GPU fences, no CPU waits), like the bus does for the
//! UI. Each ME reads the newest one (`acquire` .. `release` around its frame, as its own reader): one frame of
//! latency, no waiting.
//!
//! A patch can be capped (pool.rs, set per patch on the web page): it renders at most `fps` frames a second,
//! e.g. a slow background at 2. Between its renders it either holds the last frame or, with `blend`, crossfades
//! from the previous render to the newest over the interval (one interval behind, smooth for slow pictures): a
//! cheap blend per tick instead of the whole patch. Each second the source sums up its cost (CPU ms per frame,
//! frames rendered) for the page.
//!
//! Dropping the last handle ends the thread without waiting for it (it frees its GL objects and needs GL turns
//! for that); `join_orphans` waits for those at the end.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::gl::{self, GLuint, Headless, ShareGroup};
use crate::mixer::{Mixer, RenderTarget};
use crate::timing::{Cost, CostMeter};

use super::bus::{say, Log};
use super::slots::{Slots, SLOTS};

/// How often a patch renders.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Cap {
    /// at most this many frames a second (0: every tick)
    pub fps: f32,
    /// crossfade between renders (else hold the last one)
    pub blend: bool,
}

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
    cap: Cap,
    /// the last frame's render time
    ms: f64,
    /// the last second's
    cost: Option<Cost>,
    /// load time
    load_ms: f64,
    /// "unsupported: ..." from the load report
    note: Option<String>,
    /// patch variables the switcher sets (`onAir`), applied before the next frame
    vars: Vec<(String, f64)>,
    /// the patch's out animation: the number variable `outSeconds` it sets (as of its last frame)
    out_seconds: Option<f64>,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    frames: Slots,
}

/// The bus's side of a source.
pub struct Source {
    pub name: String,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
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
                cap: Cap::default(),
                ms: 0.0,
                cost: None,
                load_ms: 0.0,
                note: None,
                vars: vec![],
                out_seconds: None,
            }),
            wake: Condvar::new(),
            frames: Slots::default(),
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
        Ok(Source { name, shared, thread: Some(thread) })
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
    /// The last second's cost (None in the first second).
    pub fn cost(&self) -> Option<Cost> {
        self.shared.state.lock().unwrap().cost
    }
    pub fn held(&self) -> bool {
        self.shared.state.lock().unwrap().held
    }

    /// Asks for the next frame (`cap`: how often the patch renders).
    pub fn tick(&self, frame: u64, cap: Cap) {
        let mut s = self.shared.state.lock().unwrap();
        s.tick = frame;
        s.cap = cap;
        self.shared.wake.notify_all();
    }

    /// Runs from now on with its time starting at 0 (a take of a held source, a hot cut, restart turned off).
    /// Sets the patch's number variable `name` before its next frame (patch.setVarValue).
    pub fn set_var(&self, name: &str, v: f64) {
        let mut s = self.shared.state.lock().unwrap();
        s.vars.retain(|(n, _)| n != name);
        s.vars.push((name.to_string(), v));
    }

    /// How long the patch's own out animation takes (its variable `outSeconds`), if it has one.
    pub fn out_seconds(&self) -> Option<f64> {
        self.shared.state.lock().unwrap().out_seconds
    }

    pub fn start(&self) {
        let mut s = self.shared.state.lock().unwrap();
        s.held = false;
        s.restart_clock = true;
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

    /// Failed to load, or loading / running.
    pub fn failed(&self) -> bool {
        matches!(self.status(), Status::Failed(_))
    }
}

impl Drop for Source {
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
    let all: Vec<_> = ORPHANS.lock().unwrap().drain(..).collect();
    for t in all {
        let _ = t.join();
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
    let mut cap = Cap::default();
    let mut meter = CostMeter::default();
    // with a capped blend: the previous and the newest render, and when the newest was made
    let mut blend: Option<(Mixer, RenderTarget, RenderTarget)> = None;
    let mut gpu = crate::gpu_timer::GpuTimers::new(&ctx, 1);
    let mut gpu_out = [None];
    let mut rendered: Option<Instant> = None;
    let mut vars: Vec<(String, f64)> = vec![];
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
            cap = s.cap;
            vars.append(&mut s.vars);
        }
        // capped: render once the interval is over (a little early rather than a tick late)
        let interval = if cap.fps > 0.0 { 1.0 / cap.fps as f64 } else { 0.0 };
        let since = rendered.map_or(f64::MAX, |r| r.elapsed().as_secs_f64());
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
            for (n, v) in vars.drain(..) {
                engine.set_var_value(&n, crate::engine::Value::Num(v));
            }
            engine.loading = false;
            engine.fps_limit_slack_ms = 1.0;
            engine.frame(crate::CLOCK_BASE + start.elapsed().as_secs_f64());
            rendered = Some(Instant::now());
        }
        let blit = |from: GLuint, to: GLuint| unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
        };
        if cap.blend && cap.fps > 0.0 {
            if blend.is_none() {
                blend = Some((Mixer::new(g)?, RenderTarget::new(g, w, h)?, RenderTarget::new(g, w, h)?));
            }
            let (mixer, prev, cur) = blend.as_mut().unwrap();
            if due {
                // the newest becomes the previous one; the very first render is both
                std::mem::swap(prev, cur);
                blit(work.fbo, cur.fbo);
                if first {
                    blit(work.fbo, prev.fbo);
                }
            }
            let k = (rendered.map_or(0.0, |r| r.elapsed().as_secs_f64()) / interval).clamp(0.0, 1.0) as f32;
            mixer.weighted_sum(g, slots[slot].fbo, w, h, &[(prev.texture, 1.0 - k), (cur.texture, k)]);
        } else {
            if let Some((_, a, b)) = blend.take() {
                a.delete(g);
                b.delete(g);
            }
            blit(work.fbo, slots[slot].fbo);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, work.fbo) };
        if let Some(gt) = gpu.as_mut() {
            gt.end(0);
        }
        if first {
            // before the bus can see the slot
            sh.state.lock().unwrap().textures = std::array::from_fn(|i| slots[i].texture);
        }
        sh.frames.publish(g, slot, false);
        drop(turn);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if engine.log.len() > logged {
            for l in &engine.log[logged..] {
                say(log, format!("{}{}: {}", tag, name, l));
            }
            logged = engine.log.len();
        }
        if due {
            meter.add(ms as f32, turn_ms);
        }
        let out = engine.get_var("outSeconds").map(|i| engine.var_value(i)).and_then(|v| match v {
            crate::engine::Value::Num(n) if *n > 0.0 => Some(*n),
            _ => None,
        });
        let mut s = sh.state.lock().unwrap();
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
    if let Some(gt) = gpu.as_mut() {
        gt.delete();
    }
    sh.frames.delete(&ctx.gl);
    work.delete(&ctx.gl);
    if let Some((_, a, b)) = blend.take() {
        a.delete(&ctx.gl);
        b.delete(&ctx.gl);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Capped at 2 a second with a crossfade, ticked 30 times a second: about 2 renders a second, a frame on every
    /// tick all the same.
    #[test]
    fn a_capped_source_renders_less() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let patch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/bauchbinde/video/01-bg-gradient/patch.json");
        let gl = Headless::new(16, 16).unwrap();
        let s = Source::spawn("bg".into(), patch.to_string_lossy().into_owned(), gl.share_group(), (32, 18), false, Default::default(), String::new()).unwrap();
        let cap = Cap { fps: 2.0, blend: true };
        let t = Instant::now();
        let mut tick = 0;
        while s.cost().is_none_or(|_| t.elapsed() < Duration::from_millis(2300)) && t.elapsed() < Duration::from_secs(10) {
            tick += 1;
            s.tick(tick, cap);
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
