//! One switcher ME on its own thread: PGM and PVW from the show's scenes (sources shared between MEs: sources.rs), AUTO / CUT /
//! FTB, its key layers, automix, its outputs (DeckLink, Syphon, the output window) and its own GL context.
//! Every scene renders on a thread of its own (source_thread.rs): loading one never stalls the program; the ME mixes
//! the newest frames and presents them. The show clock (clock.rs) paces the MEs together: the master ME advances
//! it, the others render at each tick.
//! The context shares textures with the UI thread's: every frame the ME copies the program and the preview into
//! one of three textures and publishes it (`Frames`), and the UI thread shows the newest in the multiview. They have
//! the multiview's tile size (at most TILE_W wide), not the ME's: less to write and to read each frame.
//!
//! What fails takes only itself down: a scene that crashes keeps its last frame on air (source_thread.rs), an output that
//! fails is closed while the ME goes on at the same frame rate and is opened again by itself (outputs.rs), a crash in
//! the ME's own frame costs that frame (health.rs). The web page shows all of it (`MeView::warnings`).
//!
//! The parts, each in its file: pacing (the show clock's tick, the frame rate, the display's refreshes), program (PGM,
//! PVW, AUTO / CUT / FTB, loading), keys (the key layers), feeds (what each output gets, composed), outputs (the
//! routed outputs and the output window), health (crashes, drops and their cause, stage times), automix.

mod automix;
mod feeds;
mod health;
mod keys;
mod outputs;
mod pacing;
mod program;

use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laterna_algo_frametime::{self as timing, Stage};
use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, RenderTarget, ShareGroup};
use laterna_core::catalog::{key_by_name, Scene};
use laterna_core::command::{IdentifyAsk, MeCommand};
use laterna_core::mixer::Mixer;
use laterna_core::show_state::PerFrame;

use super::show::MeParts;
use super::slots::{Slots, SLOTS};
use super::source_thread::{catch, SourceThread};
use automix::Automix;
use feeds::Feeds;
use health::Health;
use keys::KeyLayer;
use outputs::MeOutputs;
use pacing::Pacing;
use program::{Dest, Program};

pub use laterna_core::show_config::{MeConfig, MeSpec};
pub use laterna_core::snapshot::{KeyLayerView, MeView};
pub use outputs::{apply_routes, retry_outputs, MakeOutputs, OutSurface, RoutePhase};

pub struct MeSettings {
    pub rate: f64,
    /// starts with automix on
    pub automix: bool,
    pub fps: f64,
    /// swaps of the output window wait for the display (and pace the ME)
    pub vsync: bool,
    pub show: MeParts,
    pub clock: Arc<super::clock::Clock>,
    /// this ME advances the show clock (else it waits for its ticks)
    pub master: bool,
    /// this ME's number: its reader number for shared sources
    pub reader: usize,
}

pub enum Cmd {
    Me(MeCommand),
    /// a scene was saved in the editor: its id ("pgm:" first: reload it on air too)
    Saved(String),
    /// a value edited in the editor (a content param, e.g. "port/<op>/<port>") for the copies of `scene` here;
    /// those on air (PGM, a key on) only with `on_air`
    Edit { scene: String, param: String, value: serde_json::Value, on_air: bool },
    /// the output window shown (presented by the ME from now on) or hidden (None)
    Window(Option<Arc<OutSurface>>),
    /// another frame rate (an output with a clock keeps its own)
    Fps(f64),
    /// a new routing (all MEs' routes; the ME takes its own), one step of apply_routes; answers when done
    Route(Vec<laterna_core::route::Route>, RoutePhase, Sender<Result<(), String>>),
    /// these outputs (the ME takes its own) show the test image instead of their feeds; asked again all the time
    Identify(Vec<IdentifyAsk>),
    Quit,
}

/// The ME's frames for the UI: triple-buffered (slots.rs; the flag: it has a preview).
pub struct Frames {
    /// the ME's frame size
    pub width: i32,
    pub height: i32,
    /// the textures' size (the multiview's tile size)
    pub tex_w: i32,
    pub tex_h: i32,
    /// per slot: (program texture, preview texture), shared with the UI context
    pub textures: [(GLuint, GLuint); SLOTS],
    pub slots: Slots,
    /// how far the ME got (timing.rs `Lap::last`)
    pub mark: Arc<std::sync::atomic::AtomicU64>,
}

pub struct MeHandle {
    pub name: String,
    pub frames: Arc<Frames>,
    pub view: Arc<Mutex<MeView>>,
    pub window: Option<(Option<usize>, bool)>,
    tx: Sender<Cmd>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MeHandle {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    /// for another thread (the web page applies routings)
    pub fn sender(&self) -> Sender<Cmd> {
        self.tx.clone()
    }
}

impl Drop for MeHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub type Log = Arc<Mutex<VecDeque<String>>>;

pub fn say(log: &Log, s: String) {
    eprintln!("{}", s);
    super::watchdog::write(&s);
    let mut l = log.lock().unwrap();
    l.push_back(s);
    while l.len() > 200 {
        l.pop_front();
    }
}

/// Starts the ME thread; returns once its context, outputs and frame textures exist (or failed).
pub fn start(spec: MeSpec, group: ShareGroup, settings: MeSettings, make_outputs: MakeOutputs, log: Log, prefix: bool) -> Result<MeHandle, String> {
    let (tx, rx) = channel();
    let (ready_tx, ready_rx) = channel::<Result<Arc<Frames>, String>>();
    let view = Arc::new(Mutex::new(MeView::default()));
    let (name, window) = (spec.name.clone(), spec.window);
    let view2 = view.clone();
    let thread = std::thread::Builder::new()
        .name(format!("ME {}", spec.name))
        .spawn(move || {
            let tag = if prefix { format!("{}: ", spec.name) } else { String::new() };
            let guard = gl::serial();
            let me = Me::new(spec, group, settings, make_outputs, log, view2, tag);
            if guard.is_some() {
                if let Ok(b) = &me {
                    b.gl.release_current();
                }
            }
            drop(guard);
            let mut me = match me {
                Ok(b) => b,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(me.frames.clone()));
            me.run(rx);
        })
        .map_err(|e| e.to_string())?;
    let frames = ready_rx.recv().map_err(|_| format!("ME {}: thread ended", name))??;
    Ok(MeHandle { name, frames, view, window, tx, thread: Some(thread) })
}

/// The multiview tile size for frames of `w` x `h`: at most TILE_W wide, same aspect.
fn tile_size(w: i32, h: i32) -> (i32, i32) {
    if w <= super::TILE_W {
        (w, h)
    } else {
        (super::TILE_W, ((h as i64 * super::TILE_W as i64) / w.max(1) as i64).max(1) as i32)
    }
}

/// Bilinear filtering, for a texture that is drawn scaled.
fn linear(g: &gl::Gl, tex: GLuint) {
    unsafe {
        (g.BindTexture)(gl::TEXTURE_2D, tex);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR);
        (g.TexParameteri)(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR);
        (g.BindTexture)(gl::TEXTURE_2D, 0);
    }
}

/// An ME's frame size: its "width" / "height", else the size its outputs need (a DeckLink mode), else 1920x1080.
fn frame_size(c: &MeConfig, mut needed: impl Iterator<Item = (i32, i32)>) -> Result<(i32, i32), String> {
    let first = needed.next();
    if let Some(other) = needed.find(|s| Some(*s) != first) {
        return Err(format!("outputs need different frame sizes: {:?} and {:?}", first.unwrap(), other));
    }
    let (dw, dh) = first.unwrap_or((1920, 1080));
    Ok((c.width.unwrap_or(dw), c.height.unwrap_or(dh)))
}

/// Frames in a row an ME may crash in before it stops.
const MAX_CRASHES: u32 = 100;

/// Field order = drop order: sources and targets before the context.
struct Me {
    program: Program,
    keys: Vec<KeyLayer>,
    show: MeParts,
    /// the scenes as of this frame
    scenes: Arc<Vec<Scene>>,
    /// what this frame reads of the show's state (caps, scales, restart)
    per_frame: Arc<PerFrame>,
    reader: usize,
    group: ShareGroup,
    mixer: Mixer,
    /// (program target, preview target) per slot of `frames`, made in this context, at the tile size
    slots: Vec<(RenderTarget, RenderTarget)>,
    /// the preview composed at the ME's size before it shrinks into its slot
    pvw_full: RenderTarget,
    frames: Arc<Frames>,
    outputs: MeOutputs,
    feeds: Feeds,
    health: Health,
    pacing: Pacing,
    automix: Option<Automix>,
    /// the backgrounds automix had last
    recent: VecDeque<String>,
    /// the ME's brightness 0..1 (everything it sends out; the show's state keeps it)
    brightness: f64,
    /// the slot of `frames` this frame goes into
    slot: usize,
    name: String,
    gl: OffscreenGlContext,
    width: i32,
    height: i32,
    started: Instant,
    log: Log,
    tag: String,
    view: Arc<Mutex<MeView>>,
    frame: u64,
}

impl Me {
    fn new(spec: MeSpec, group: ShareGroup, s: MeSettings, make_outputs: MakeOutputs, log: Log, view: Arc<Mutex<MeView>>, tag: String) -> Result<Me, String> {
        // the outputs first: a DeckLink mode decides the frame size
        let outputs = MeOutputs::open(&spec.routes, make_outputs, &log, &tag);
        let feeds = Feeds::new(&spec.routes);
        let (width, height) = frame_size(&spec.config, outputs.sizes())?;
        let gl = OffscreenGlContext::new_shared(&group, width, height)?;
        let group = gl.share_group();
        let mixer = Mixer::new(&gl.gl)?;
        let (tex_w, tex_h) = tile_size(width, height);
        let mut slots = vec![];
        for _ in 0..SLOTS {
            slots.push((RenderTarget::new(&gl.gl, tex_w, tex_h)?, RenderTarget::new(&gl.gl, tex_w, tex_h)?));
        }
        for (a, b) in &slots {
            for t in [a, b] {
                linear(&gl.gl, t.texture);
            }
        }
        let pvw_full = RenderTarget::new(&gl.gl, width, height)?;
        let textures = std::array::from_fn(|i| (slots[i].0.texture, slots[i].1.texture));
        unsafe { (gl.gl.Finish)() };
        let health = Health::new(&gl);
        let frames = Arc::new(Frames { width, height, tex_w, tex_h, textures, slots: Slots::default(), mark: health.progress() });
        let pacing = Pacing::new(s.clock, s.master, s.fps, outputs.frame_rate(), s.vsync);
        let keys = spec.config.keys.unwrap_or(2);
        let scenes = s.show.catalog.scenes();
        let per_frame = s.show.state.per_frame();
        let mut b = Me {
            program: Program::new(s.rate),
            keys: (0..keys).map(|_| KeyLayer::default()).collect(),
            show: s.show,
            scenes,
            per_frame,
            reader: s.reader,
            group,
            mixer,
            slots,
            pvw_full,
            frames,
            outputs,
            feeds,
            health,
            pacing,
            automix: s.automix.then(|| Automix::new(automix::BEATS, false)),
            recent: Default::default(),
            brightness: 1.0,
            slot: 0,
            name: spec.name.clone(),
            gl,
            width,
            height,
            started: Instant::now(),
            log,
            tag,
            view,
            frame: 0,
        };
        b.say(format!("{}x{} on {}", width, height, b.gl.gl.string(gl::RENDERER)));
        b.power_up();
        Ok(b)
    }

    /// Program and preview as they were when the show last ran. The first time (or if those scenes are gone): black
    /// on program, the first background on preview. Keys and FTB start off.
    fn power_up(&mut self) {
        if let Some((pgm, pvw)) = self.show.state.last_on(&self.name) {
            // the program first: it lands first, so a scene on both is one running copy
            for (id, dest) in [(pgm, Dest::Pgm), (pvw, Dest::Pvw { reloaded: false })] {
                if let Some(i) = id.and_then(|id| self.index_of(&id)) {
                    self.load(i, dest, false);
                }
            }
        }
        if self.program.loading.is_empty() {
            self.cue(self.scenes.iter().position(|e| !key_by_name(&e.name)).unwrap_or(0));
        }
    }

    fn say(&self, s: impl Into<String>) {
        say(&self.log, format!("{}{}", self.tag, s.into()));
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.scenes.iter().position(|e| e.id == id)
    }

    /// Every source this ME shows or has ready: program, preview, the keys'.
    fn sources(&self) -> impl Iterator<Item = &Arc<SourceThread>> {
        [&self.program.pgm, &self.program.pvw].into_iter().flatten().chain(self.keys.iter().filter_map(|d| d.src.as_ref()))
    }

    /// The frame loop: pace → commands → program → keys → compose → present → publish, until told to quit.
    fn run(&mut self, rx: Receiver<Cmd>) {
        loop {
            self.health.begin_frame();
            self.pacing.tick();
            self.health.mark(Stage::Clock);
            self.scenes = self.show.catalog.scenes();
            self.per_frame = self.show.state.per_frame();
            let guard = self.gl.turn();
            self.health.mark(Stage::Turn);
            match catch(|| self.commands(&rx)) {
                Ok(true) => break,
                Ok(false) => {}
                Err(e) => self.crash(e),
            }
            let (dt, missed) = self.pacing.since_last(self.outputs.window.as_deref());
            let late = self.frame > 0 && missed > 0 && self.started.elapsed().as_secs_f64() > 1.0;
            self.health.late(late, missed);
            let res = match catch(|| self.frame(dt)) {
                Ok(r) => {
                    self.health.crashes = 0;
                    r
                }
                Err(e) => {
                    self.health.crashes += 1;
                    self.crash(e.clone());
                    // no output paced this frame
                    std::thread::sleep(Duration::from_secs_f64(self.pacing.period()));
                    if self.health.crashes < MAX_CRASHES { Ok(()) } else { Err(e) }
                }
            };
            drop(guard);
            if let Err(e) = res {
                self.say(format!("stopped: {}", e));
                self.view.lock().unwrap().error = Some(e);
                // keep the thread (and its frames) until the UI quits
                for c in rx.iter() {
                    if matches!(c, Cmd::Quit) {
                        break;
                    }
                }
                break;
            }
            self.publish_view();
            self.pacing.wait(self.outputs.window.as_deref());
            self.health.mark(Stage::Pace);
            self.end_frame(dt, late);
        }
        self.close();
    }

    /// One frame, in the stages the timing shows: transitions, sources, compose, outputs, window, multiview.
    fn frame(&mut self, dt: f64) -> Result<(), String> {
        let mix = self.advance(dt);
        self.health.mark(Stage::Commands);
        let tex = self.tick_sources(dt)?;
        self.health.mark(Stage::Sources);
        self.health.poll_gpu(&self.gl.gl);
        self.health.gpu_begin(0);
        self.compose_feeds(mix, &tex);
        self.health.mark(Stage::Compose);
        self.health.gpu_end(0);
        self.health.gpu_begin(1);
        self.present_outputs();
        self.health.mark(Stage::Outputs);
        self.health.gpu_end(1);
        self.present_window();
        self.health.mark(Stage::Window);
        self.health.gpu_begin(2);
        self.multiview(&tex);
        self.health.gpu_end(2);
        self.health.mark(Stage::Multiview);
        Ok(())
    }

    /// The commands waiting, the outputs' retries and automix's next move; true: quit.
    fn commands(&mut self, rx: &Receiver<Cmd>) -> bool {
        for c in rx.try_iter() {
            match c {
                Cmd::Me(c) => {
                    if let Some(m) = &mut self.automix {
                        match c {
                            MeCommand::Cut | MeCommand::Auto | MeCommand::Program(_) => m.operator_took(),
                            MeCommand::Cue(_) => m.operator_cued(),
                            _ => {}
                        }
                    }
                    self.act(c)
                }
                Cmd::Saved(id) => self.reload_saved(&id),
                Cmd::Edit { scene, param, value, on_air } => self.edit_value(&scene, &param, value, on_air),
                Cmd::Fps(fps) => self.pacing.set_fps(fps),
                Cmd::Window(w) => {
                    if w.is_none() {
                        // the window's surface is no longer this context's
                        self.gl.make_current_surfaceless();
                    }
                    self.outputs.set_window(w);
                    self.pacing.window_changed();
                }
                Cmd::Route(routes, phase, ack) => {
                    let _ = ack.send(self.reroute(&routes, phase));
                }
                Cmd::Identify(asked) => {
                    let mine = asked.into_iter().filter(|a| a.route.me == self.name).collect();
                    if let Err(e) = self.outputs.identify.set(&self.gl.gl, mine, (self.width, self.height), self.pacing.fps_cfg) {
                        self.say(format!("test image: {}", e));
                    }
                }
                Cmd::Quit => return true,
            }
        }
        self.retry_step();
        if let Some(a) = self.automix_step() {
            self.act(a);
        }
        false
    }

    /// The transitions one frame on: AUTO (its mix; the take once it ends), the keys' fades, FTB.
    fn advance(&mut self, dt: f64) -> f64 {
        let (mix, done) = self.program.transition.step(Instant::now(), dt);
        if done {
            self.swap();
        }
        self.step_keys();
        mix
    }

    /// Finished loads to their place, the sources told to render their next frame (on their threads), the feeds'
    /// framebuffers made, and the sources' newest frames taken.
    fn tick_sources(&mut self, dt: f64) -> Result<Textures, String> {
        self.land();
        self.arm();
        self.rescale();
        self.frame += 1;
        // the program first: when the ME falls behind, the preview renders only every 4th frame (not during
        // AUTO: then it is going on air)
        let auto = self.program.transition.auto.is_some();
        let pvw_due = auto || dt <= 1.25 * self.pacing.period() || self.frame % 4 == 0;
        // on air every frame (or as capped); behind: off-air keys like the preview
        let tick = |s: &Arc<SourceThread>| s.tick(self.pacing.tick, self.per_frame.cap(&s.name));
        if let Some(s) = &self.program.pgm {
            tick(s);
        }
        if let (Some(s), true) = (&self.program.pvw, pvw_due) {
            tick(s);
        }
        for d in &self.keys {
            if let (Some(s), true) = (&d.src, d.state.level > 0.0 || d.state.on || pvw_due) {
                tick(s);
            }
        }
        let pvw = self.program.pvw.as_ref().filter(|_| auto);
        let keys = self.keys.iter().filter(|d| d.state.level > 0.0).filter_map(|d| d.src.as_ref());
        self.health.count_missed(self.program.pgm.iter().chain(pvw).chain(keys));
        let window = self.outputs.window.is_some();
        self.feeds.make(&self.gl.gl, self.outputs.routes(), window, (self.width, self.height))?;
        let (g, r) = (&self.gl.gl, self.reader);
        Ok(Textures {
            pgm: self.program.pgm.as_ref().and_then(|s| s.acquire(g, r)),
            pvw: self.program.pvw.as_ref().and_then(|s| s.acquire(g, r)),
            keys: self.keys.iter().map(|d| d.src.as_ref().and_then(|s| s.acquire(g, r))).collect(),
        })
    }

    /// Every feed composed; the program also into the multiview's slot, before the brightness.
    fn compose_feeds(&mut self, mix: f64, tex: &Textures) {
        let keep = (1.0 - self.program.transition.ftb) as f32;
        let mut layers = vec![];
        if let Some(t) = tex.pgm {
            layers.push((t, (1.0 - mix) as f32));
        }
        if let (Some(t), true) = (tex.pvw, self.program.transition.auto.is_some()) {
            layers.push((t, mix as f32));
        }
        let keys: Vec<Option<(GLuint, f32)>> = self.keys.iter().zip(&tex.keys).map(|(d, t)| Some(((*t)?, d.state.level as f32))).collect();
        let size = (self.width, self.height);
        self.feeds.compose_program(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, &layers, &keys);
        self.multiview_program();
        self.feeds.finish(&self.mixer, &self.gl.gl, self.gl.fbo, size, keep, self.brightness, &layers, &keys);
    }

    /// The program for the UI, shrunk into a slot that is neither the newest nor being read: before the brightness, so
    /// that the multiview can be judged while the outputs are dark.
    fn multiview_program(&mut self) {
        self.slot = self.frames.slots.begin_write(&self.gl.gl).unwrap_or(0);
        self.shrink(self.gl.fbo, self.slots[self.slot].0.fbo);
    }

    /// A full frame into a texture of the multiview's tile size.
    fn shrink(&self, from: GLuint, to: GLuint) {
        let g = &self.gl.gl;
        let (w, h, tw, th) = (self.width, self.height, self.frames.tex_w, self.frames.tex_h);
        let filter = if (tw, th) == (w, h) { gl::NEAREST } else { gl::LINEAR };
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, from);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, to);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, tw, th, gl::COLOR_BUFFER_BIT, filter as u32);
        }
    }

    /// The rest of the frame for the UI: the preview (with what the next take shows) beside the program; then the
    /// sources' frames are released.
    fn multiview(&mut self, tex: &Textures) {
        let g = &self.gl.gl;
        let (w, h) = (self.width, self.height);
        if let Some(t) = tex.pvw {
            self.mixer.weighted_sum(g, self.pvw_full.fbo, w, h, &[(t, 1.0)]);
            // what the next take shows: the keys that stay on, and the tied ones switched
            let after: Vec<(GLuint, f32)> = self.keys.iter().zip(&tex.keys).filter(|(d, _)| d.state.on != d.state.tie).filter_map(|(_, t)| Some(((*t)?, 1.0))).collect();
            self.mixer.over(g, self.pvw_full.fbo, w, h, &after);
            self.shrink(self.pvw_full.fbo, self.slots[self.slot].1.fbo);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo) };
        // fences, no glFinish: the UI's GPU waits for this frame, the sources' GPUs for these reads
        for src in self.sources() {
            src.release(g, self.reader);
        }
        self.frames.slots.publish(g, self.slot, tex.pvw.is_some());
    }

    /// The frame's times into the second's statistics; once a second: what dropped and why, and the costs.
    fn end_frame(&mut self, dt: f64, late: bool) {
        let Some(w) = self.health.end_frame(dt, late) else { return };
        self.pacing.fps = w.fps as f64;
        if w.late > 0 {
            self.say(format!(
                "{} late frame{} in the last second ({:.0} fps, the longest {:.0} ms; the busiest frame, ms: {})",
                w.late,
                if w.late == 1 { "" } else { "s" },
                w.fps,
                w.worst_ms,
                timing::describe(&w.worst)
            ));
        }
        let cause = self.drop_cause(&w);
        self.health.end_second(cause);
        self.pacing.swap_worst = 0.0;
        let mut v = self.view.lock().unwrap();
        v.timing = Some(w);
        v.drops = self.health.drops.clone();
        drop(v);
        for s in self.sources() {
            if let Some(c) = s.cost() {
                self.show.costs.set(&s.name, c);
            }
        }
    }

    fn publish_view(&mut self) {
        let warnings = self.warnings();
        let now = Instant::now();
        let window = self.outputs.window.as_deref();
        let t = &self.program.transition;
        let mut v = self.view.lock().unwrap();
        v.pgm = self.program.pgm.as_ref().map(|s| (s.name.clone(), s.ms()));
        v.pvw = self.program.pvw.as_ref().map(|s| (s.name.clone(), s.ms(), s.held()));
        v.loading = self.program.loading.iter().map(|(s, _)| s.name.clone()).collect();
        v.mix = t.mix(now);
        v.rate = t.rate;
        v.ftb = t.ftb;
        v.ftb_on = t.ftb_on;
        v.brightness = self.brightness;
        v.automix = self.automix.as_ref().map_or(0, |m| m.every);
        v.fps = self.pacing.fps;
        v.target_fps = self.pacing.fps_cfg;
        v.wrong_hz = self.pacing.wrong_hz(window);
        v.reloaded = self.program.reloaded_at;
        v.pace_ms = self.pacing.pace(window) * 1000.0;
        v.clocked = self.pacing.clocked;
        v.uneven_hz = self.pacing.uneven_hz(window);
        v.warnings = warnings;
        if v.down != self.outputs.down {
            v.down = self.outputs.down.clone();
        }
        v.retry_in = self.outputs.reopen.seconds();
        v.keys = self.keys.iter().map(|d| KeyLayerView { src: d.src.as_ref().map(|s| s.name.clone()), on: d.state.on, level: d.state.level, tie: d.state.tie, rate: d.state.rate }).collect();
    }

    /// The end: the sources first (their threads need GL turns to free their objects), then this context's.
    fn close(&mut self) {
        drop(self.program.pgm.take());
        drop(self.program.pvw.take());
        for d in self.keys.iter_mut() {
            drop(d.src.take());
        }
        self.program.loading.clear();
        super::source_thread::join_orphans();
        let _turn = self.gl.turn();
        self.health.delete();
        self.outputs.close(&self.gl);
        self.feeds.delete(&self.gl.gl);
        self.frames.slots.delete(&self.gl.gl);
        for (a, b) in self.slots.drain(..) {
            a.delete(&self.gl.gl);
            b.delete(&self.gl.gl);
        }
        self.pvw_full.delete(&self.gl.gl);
        self.mixer.delete(&self.gl.gl);
    }
}

/// `src` is the scene `name`, and running: a crashed or stuck one is loaded again when it is asked for.
fn runs(src: &Option<Arc<SourceThread>>, name: &str) -> bool {
    src.as_ref().is_some_and(|s| s.name == name && s.healthy())
}

/// The sources' frames taken for this frame (released at its end).
struct Textures {
    pgm: Option<GLuint>,
    pvw: Option<GLuint>,
    keys: Vec<Option<GLuint>>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::live::clock::Clock;
    use crate::live::route::Route;
    use crate::live::sources::Ask;
    use laterna_core::command::{KeyCommand, SceneId};

    pub(crate) fn png_outputs(routes: &[Route]) -> Result<Vec<Box<dyn laterna_core::output::Output>>, String> {
        outputs::tests::png_outputs(routes)
    }

    /// The bauchbinde scenes as one group, the state in memory (the show's own state.json, made on the web page, does
    /// not change the tests).
    pub(crate) fn test_show() -> super::super::show::Show {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/bauchbinde");
        let groups = vec![laterna_core::show_config::Group { name: "video".into(), folder: root.join("video"), restart: None }];
        super::super::show::tests::show_in_memory(&root, groups).0
    }

    pub(crate) fn count(dir: &std::path::Path) -> usize {
        std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
    }

    /// A key whose scene has an out animation (`outSeconds`, set from outside here, as the patch would): going off
    /// sets `onAir` to 0 and keeps the key up for that long.
    #[test]
    fn key_plays_its_out_animation() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let show = test_show();
        let e = show.catalog.scenes().iter().find(|e| e.name.contains("-lt-")).cloned().unwrap();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let src = show.sources.source(Ask { scene: &e, size: (32, 18), scale: Default::default(), fresh: true, held: false }, gl.share_group(), Default::default(), String::new()).unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while src.status() != super::super::source_thread::Status::Ready && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(src.out_seconds(), None, "no out animation: a fade");
        src.set_var("outSeconds", 0.2);
        let mut t = 0;
        while src.out_seconds().is_none() && t < 200 {
            src.tick(super::super::clock::Tick::frame(t + 1, 50.0), Default::default());
            std::thread::sleep(Duration::from_millis(20));
            t += 1;
        }
        assert_eq!(src.out_seconds(), Some(0.2));
        let mut d = KeyLayer::default();
        d.set_source(src.clone());
        d.state.on = true;
        d.state.level = 1.0;
        d.auto(0.5);
        assert!(!d.state.on && d.state.fade.is_none() && d.state.out.is_some());
        d.step();
        assert_eq!(d.state.level, 1.0, "up while the scene animates out");
        std::thread::sleep(Duration::from_millis(250));
        d.step();
        assert_eq!(d.state.level, 0.0);
        assert!(d.src.is_none(), "off air and disarmed: unloaded");
    }

    /// A show started again has its last program and preview, also the same scene on both.
    #[test]
    fn starts_as_it_was() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let show = test_show();
        let ids: Vec<String> = show.catalog.scenes().iter().map(|e| e.id.clone()).collect();
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        for (pgm, pvw) in [(0, 1), (1, 1)] {
            let want = (Some(ids[pgm].clone()), Some(ids[pvw].clone()));
            show.state.set_last_on("A", want.clone());
            let settings = MeSettings { rate: 1.0, automix: false, fps: 30.0, vsync: false, show: show.for_me(), clock: Default::default(), master: true, reader: 0 };
            let spec = MeSpec { name: "A".into(), folder: None, config: MeConfig { width: Some(32), height: Some(18), ..Default::default() }, routes: vec![], window: None };
            let a = start(spec, gl.share_group(), settings, png_outputs, Default::default(), false).unwrap();
            let until = Instant::now() + Duration::from_secs(20);
            while a.view.lock().unwrap().on() != Some(want.clone()) {
                assert!(Instant::now() < until, "{:?} is not {:?}", a.view.lock().unwrap().on(), want);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// Two MEs take the same key: one source renders it for both. It restarts on take (an lt- scene), so each ME
    /// also has a fresh copy waiting at its first frame, which goes on air with the key.
    #[test]
    fn mes_share_a_source() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let show = test_show();
        let key = show.catalog.scenes().iter().position(|e| e.name.contains("-lt-")).unwrap();
        let id = show.catalog.scenes()[key].id.clone();
        let scene = |i: usize| SceneId(show.catalog.scenes()[i].id.clone());
        assert!(show.state.per_frame().restart(&show.catalog.scenes()[key], show.catalog.groups()));
        let clock = Arc::new(Clock::default());
        let gl = OffscreenGlContext::new(16, 16).unwrap();
        let log: Log = Default::default();
        let config = MeConfig { width: Some(32), height: Some(18), keys: Some(3), ..Default::default() };
        let settings = |reader: usize| MeSettings { rate: 0.1, automix: false, fps: 30.0, vsync: false, show: show.for_me(), clock: clock.clone(), master: reader == 0, reader };
        let spec = |name: &str| MeSpec { name: name.into(), folder: None, config: config.clone(), routes: vec![], window: None };
        let a = start(spec("A"), gl.share_group(), settings(0), png_outputs, log.clone(), true).unwrap();
        let b = start(spec("B"), gl.share_group(), settings(1), png_outputs, log.clone(), true).unwrap();
        for h in [&a, &b] {
            h.send(Cmd::Me(MeCommand::Key(2, KeyCommand::Source(scene(key)))));
        }
        std::thread::sleep(Duration::from_millis(600));
        let view = |h: &MeHandle| h.view.lock().unwrap().keys.clone();
        assert_eq!(view(&a).len(), 3, "three key layers");
        assert_eq!(view(&a)[2].src.as_deref(), Some(id.as_str()));
        assert_eq!(view(&b)[2].src.as_deref(), Some(id.as_str()));
        assert_eq!(show.sources.live_sources(&show.catalog.find(&id).unwrap().file), 1, "one source for both MEs (the fresh copies are their own)");
        for h in [&a, &b] {
            h.send(Cmd::Me(MeCommand::Key(2, KeyCommand::Cut)));
        }
        std::thread::sleep(Duration::from_millis(400));
        assert!(view(&a)[2].on && view(&b)[2].on);
        assert!(!view(&a)[2].tie);
        // armed from the grid: the source again (tapped: armed), tapped once more: disarmed
        a.send(Cmd::Me(MeCommand::Key(1, KeyCommand::Arm(scene(key)))));
        std::thread::sleep(Duration::from_millis(100));
        assert!(view(&a)[1].tie);
        a.send(Cmd::Me(MeCommand::Key(1, KeyCommand::Arm(scene(key)))));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!view(&a)[1].tie);
        // restart on take on preview: cued, it runs there; its fresh copy loads meanwhile and goes on air at the CUT
        a.send(Cmd::Me(MeCommand::Cue(scene(key))));
        std::thread::sleep(Duration::from_millis(1200));
        a.send(Cmd::Me(MeCommand::Cut));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(a.view.lock().unwrap().pgm.as_ref().map(|p| p.0.clone()).as_deref(), Some(id.as_str()));
        let log_text = log.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
        assert!(!log_text.contains("not loaded yet"), "{}", log_text);
        let t0 = clock.now();
        std::thread::sleep(Duration::from_millis(300));
        assert!(clock.now() > t0, "A drives the show clock");
        // a PGM button changes only the program: the scene on preview goes on air and stays on preview
        let bg = show.catalog.scenes().iter().position(|e| !e.name.contains("-lt-")).unwrap();
        let bg_id = show.catalog.scenes()[bg].id.clone();
        let rows = |h: &MeHandle| {
            let v = h.view.lock().unwrap();
            (v.pgm.as_ref().map(|p| p.0.clone()), v.pvw.as_ref().map(|p| p.0.clone()))
        };
        a.send(Cmd::Me(MeCommand::Cue(scene(bg))));
        std::thread::sleep(Duration::from_millis(800));
        a.send(Cmd::Me(MeCommand::Program(scene(bg))));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(rows(&a), (Some(bg_id.clone()), Some(bg_id.clone())));
        a.send(Cmd::Me(MeCommand::Program(scene(key))));
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(rows(&a), (Some(id.clone()), Some(bg_id.clone())), "preview untouched");
        // by id: what a rescan changes does not matter
        let third = show.catalog.scenes().iter().find(|e| e.id != id && e.id != bg_id).unwrap().id.clone();
        a.send(Cmd::Me(MeCommand::Cue(SceneId(third.clone()))));
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(rows(&a).1, Some(third.clone()));
        a.send(Cmd::Me(MeCommand::Cue("no/such".into())));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(rows(&a).1, Some(third.clone()), "an unknown id does nothing");
        assert!(log.lock().unwrap().iter().any(|l| l.contains("no/such: no such scene")));
        // the scene on air can be cued too (as on an ATEM): on both rows
        a.send(Cmd::Me(MeCommand::Cue(scene(key))));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(rows(&a), (Some(id.clone()), Some(id.clone())), "on air and on preview");
        drop((a, b));
    }
}
