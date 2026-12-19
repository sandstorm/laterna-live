//! One switcher ME on its own thread: PGM and PVW from the show's source pool (pool.rs), AUTO / CUT /
//! FTB, its key layers, automix, its outputs (DeckLink, Syphon, the output window) and its own GL context.
//! Every patch renders on a thread of its own (scene_thread.rs): loading one never stalls the program; the ME mixes
//! the newest frames and presents them. The show clock (clock.rs) paces the MEs together: the master ME advances
//! it, the others render at each tick.
//! The context shares textures with the UI thread's: every frame the ME copies the program and the preview into
//! one of three texture slots and publishes it, and the UI thread shows the newest slot in the multiview. The
//! slots have the multiview's tile size (at most TILE_W wide), not the ME's: less to write and to read each frame.
//!
//! What fails takes only itself down: a patch that crashes keeps its last frame on air (scene_thread.rs), an output that
//! fails is closed while the ME goes on at the same frame rate and is opened again by itself (reopen.rs), a crash in the ME's own frame costs that frame. The
//! web page shows all of it (`MeView::warnings`).
//!
//! Key layers (downstream keys, "keyN" in routes; the ME's "keys", default 2) lie over the program, after the
//! PGM/PVW mix: any patch of the pool, keyed by its alpha (premultiplied), each with ON AIR (cut), AUTO (a fade
//! at its own rate) and TIE (it goes on or off with the next CUT / AUTO). FTB fades them too. The preview shows the
//! keys that will be on after the next take.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laterna_base_gl::{self as gl, GLuint, Context, ShareGroup, WindowSurface};
use laterna_core::mixer::Mixer;
use laterna_base_gl::RenderTarget;
use laterna_core::output::Output;

use super::automix::{Automix, Move, Sees};
use super::slots::{Slots, SLOTS};
use super::clock::{Clock, Tick};
use crate::timing::{self, Lap, Stage, Stats, Times};
use super::pool::{Scene, Pool};
use super::scene_thread::{catch, SceneThread, Status};
use super::reopen::{Cards, Reopen};
use super::route::{Feed, Route, Sink};
use super::Action;

/// An ME's settings (show.json, or `live`'s command line with --folder); unset: from the outputs / the show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeConfig {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub fps: Option<f64>,
    /// its downstream key layers (default 2, at most MAX_KEYS)
    pub keys: Option<usize>,
}

impl MeConfig {
    /// From flags / show.json fields (as strings); a bad number is an error.
    pub fn from_flags(f: &HashMap<String, String>) -> Result<MeConfig, String> {
        fn num<T: std::str::FromStr>(f: &HashMap<String, String>, k: &str) -> Result<Option<T>, String> {
            f.get(k).map(|v| v.parse().map_err(|_| format!("bad {}: {}", k, v))).transpose()
        }
        let c = MeConfig { width: num(f, "width")?, height: num(f, "height")?, fps: num(f, "fps")?, keys: num(f, "keys")? };
        if c.keys.is_some_and(|k| k > MAX_KEYS) {
            return Err(format!("keys: at most {}", MAX_KEYS));
        }
        if c.width.is_some_and(|w| w <= 0) || c.height.is_some_and(|h| h <= 0) || c.fps.is_some_and(|f| f <= 0.0) {
            return Err("width, height and fps are positive".into());
        }
        Ok(c)
    }
}

/// What an ME is: a name, its settings and the outputs routed to it (route.rs).
pub struct MeSpec {
    pub name: String,
    /// its own folder, in shows from before the source pool (a group of the pool; its layout.json is merged)
    pub folder: Option<PathBuf>,
    pub config: MeConfig,
    pub routes: Vec<Route>,
    /// an output window (HDMI) for this ME at start: (display, fullscreen)
    pub window: Option<(Option<usize>, bool)>,
}

/// Opens the outputs of these routes (none of them a window), in their order (main.rs; the DeckLink devices of
/// one call start on the same frame).
pub type MakeOutputs = fn(&[Route]) -> Result<Vec<Box<dyn Output>>, String>;

/// The two steps of a new routing, each sent to every ME and waited for: first every ME closes the outputs it
/// no longer has (so a device can move to another ME), then every ME opens the ones it lacks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RoutePhase {
    Close,
    Open,
    /// no new routing: the failed outputs are tried again now, not after the wait
    Retry,
}

/// Applies a routing to running MEs: (name, command sender) per ME. Errors of single outputs are collected;
/// the MEs keep running with what opened.
pub fn apply_routes(mes: &[(String, Sender<Cmd>)], routes: &[Route]) -> Result<(), String> {
    super::route::check(routes, &mes.iter().map(|b| b.0.clone()).collect::<Vec<_>>())?;
    // (one that is switched off is closed as one that is gone)
    let on: Vec<Route> = routes.iter().filter(|r| r.on).cloned().collect();
    send_routes(mes, &on, &[RoutePhase::Close, RoutePhase::Open])
}

/// Every ME tries its failed outputs again now (it does so by itself every few seconds); returns at once.
pub fn retry_outputs(mes: &[(String, Sender<Cmd>)]) -> Result<(), String> {
    send_routes(mes, &[], &[RoutePhase::Retry])
}

fn send_routes(mes: &[(String, Sender<Cmd>)], routes: &[Route], phases: &[RoutePhase]) -> Result<(), String> {
    let mut errors = vec![];
    for &phase in phases {
        let acks: Vec<_> = mes
            .iter()
            .map(|(_, tx)| {
                let (atx, arx) = channel();
                let _ = tx.send(Cmd::Route(routes.to_vec(), phase, atx));
                arx
            })
            .collect();
        for (a, (name, _)) in acks.into_iter().zip(mes) {
            match a.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errors.push(e),
                Err(_) => errors.push(format!("ME {}: no answer", name)),
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

pub struct MeSettings {
    pub rate: f64,
    /// starts with automix on
    pub automix: bool,
    pub fps: f64,
    /// swaps of the output window wait for the display (and pace the ME)
    pub vsync: bool,
    pub pool: Arc<Pool>,
    pub clock: Arc<Clock>,
    /// this ME advances the show clock (else it waits for its ticks)
    pub master: bool,
    /// this ME's number: its reader number for shared sources
    pub reader: usize,
}

/// An ME's output window (HDMI): made by the UI thread (windows live there), presented by the ME thread, so
/// the program reaches the display at the ME's pace whatever the UI does.
pub struct OutSurface {
    pub surface: WindowSurface,
    /// the window's size in pixels (w << 32 | h), kept current by the UI thread
    size: AtomicU64,
    /// its display's refresh rate in mHz (0: unknown), kept current by the UI thread
    refresh_mhz: AtomicU64,
    /// its display (macOS: CGDirectDisplayID; 0: unknown)
    #[cfg(target_os = "macos")]
    display: std::sync::atomic::AtomicU32,
    /// what is wrong with its display's mode (display.rs), looked at by the UI thread
    advice: Mutex<Option<String>>,
}

impl OutSurface {
    pub fn new(surface: WindowSurface) -> OutSurface {
        OutSurface {
            surface,
            size: AtomicU64::new(0),
            refresh_mhz: AtomicU64::new(0),
            #[cfg(target_os = "macos")]
            display: Default::default(),
            advice: Mutex::new(None),
        }
    }
    #[cfg(target_os = "macos")]
    pub fn set_display(&self, id: u32) {
        self.display.store(id, Ordering::Relaxed);
    }
    /// Notes what is wrong with the display; whether that is new.
    pub fn set_advice(&self, a: Option<String>) -> bool {
        let mut now = self.advice.lock().unwrap();
        let new = *now != a;
        *now = a;
        new
    }
    pub fn set_refresh(&self, mhz: u32) {
        self.refresh_mhz.store(mhz as u64, Ordering::Relaxed);
    }
    /// The display's refresh rate (0: unknown).
    pub fn hz(&self) -> f64 {
        self.refresh_mhz.load(Ordering::Relaxed) as f64 / 1000.0
    }
    /// Swaps at every n-th refresh, so a 120 Hz display shows a 60 fps ME without rendering twice as often.
    fn interval(&self, fps: f64) -> i32 {
        let hz = self.hz();
        if hz <= 0.0 || fps <= 0.0 {
            return 1;
        }
        ((hz / fps).round() as i32).max(1)
    }
    pub fn set_size(&self, w: u32, h: u32) {
        self.size.store((w as u64) << 32 | h as u64, Ordering::Relaxed);
    }
    fn size(&self) -> (i32, i32) {
        let v = self.size.load(Ordering::Relaxed);
        ((v >> 32) as i32, (v & 0xffff_ffff) as i32)
    }
}

pub enum Cmd {
    Act(Action),
    /// an action naming the patch with this id (resolved here: pool indexes change with a rescan)
    ActOn(String, Action),
    /// a patch was saved in the editor: its id ("pgm:" first: reload it on air too)
    Saved(String),
    /// a value edited in the editor (a content param, e.g. "port/<op>/<port>") for the copies of `patch` here;
    /// those on air (PGM, a key on) only with `on_air`
    Edit { patch: String, param: String, value: serde_json::Value, on_air: bool },
    /// the output window shown (presented by the ME from now on) or hidden (None)
    Window(Option<Arc<OutSurface>>),
    /// another frame rate (an output with a clock keeps its own)
    Fps(f64),
    /// a new routing (all MEs' routes; the ME takes its own), one step of apply_routes; answers when done
    Route(Vec<Route>, RoutePhase, Sender<Result<(), String>>),
    /// these outputs (the ME takes its own) show the test image instead of their feeds; asked again all the time
    Identify(Vec<super::identify::Ask>),
    Quit,
}

/// the stages whose GPU time an ME measures
const GPU_STAGES: [Stage; 3] = [Stage::Compose, Stage::Outputs, Stage::Multiview];

/// How long after the display's refresh the window's frame is swapped. The window's queue may be full and free a buffer
/// only some ms after the refresh is announced; the swap would wait for it with ANGLE's lock (and so every patch). The
/// same time waited before the swap costs nothing.
#[derive(Default)]
struct SwapDelay {
    s: f64,
    /// so many swaps in a row have waited (a single one is no sign of a full queue)
    slow: u32,
}

impl SwapDelay {
    /// A swap took `waited` seconds; `refresh`: the display's period.
    fn swapped(&mut self, waited: f64, refresh: f64) {
        if waited < 0.001 {
            self.slow = 0;
            // back slowly, to find out when it is no longer needed
            self.s = (self.s - 0.000_01).max(0.0);
            return;
        }
        self.slow += 1;
        if self.slow >= 3 {
            // the rest of the period is for a late frame
            self.s = (self.s + waited).min(0.6 * refresh);
        }
    }
}

/// key layers an ME can have
pub const MAX_KEYS: usize = 8;

/// What the UI shows of a downstream key.
#[derive(Clone, Default)]
pub struct KeyLayerView {
    /// its patch
    pub src: Option<String>,
    /// on air (or fading on)
    pub on: bool,
    /// 0..1 now
    pub level: f64,
    pub tie: bool,
    pub rate: f64,
}

/// What the UI shows of an ME (the ME thread writes it every frame).
#[derive(Clone, Default)]
pub struct MeView {
    /// the selected pool entry
    pub sel: usize,
    pub pgm: Option<(String, f64)>,
    pub pvw: Option<(String, f64, bool)>,
    pub mix: Option<f64>,
    pub rate: f64,
    pub ftb: f64,
    pub ftb_on: bool,
    /// the ME's brightness 0..1
    pub brightness: f64,
    /// automix takes another scene every so many beats (0: off)
    pub automix: u16,
    /// the last second's frame timing
    pub timing: Option<timing::Second>,
    /// the frame rate the ME aims at
    pub target_fps: f64,
    /// the output window's display refreshes at this rate, which does not fit the frame rate
    pub wrong_hz: Option<f64>,
    pub fps: f64,
    /// when a save in the editor last reloaded the patch on PVW (the multiview shows RELOADED for a while)
    pub reloaded: Option<Instant>,
    /// patches loading (in the background)
    pub loading: Vec<String>,
    /// pictures that did not come, over the last minute
    pub drops: timing::Drops,
    /// the time between two frames, ms: the show's, or the display's if the output window sets the pace
    pub pace_ms: f64,
    /// a DeckLink card sets the pace: the outputs stage mostly waits for it
    pub clocked: bool,
    /// the window's display refreshes at this rate, which the ME's frames do not divide evenly
    pub uneven_hz: Option<f64>,
    /// the ME stopped: why
    pub error: Option<String>,
    /// what is wrong now while the ME goes on: crashed patches it shows, failed outputs, a crash of its own
    pub warnings: Vec<String>,
    /// its failed outputs and why
    pub down: Vec<(Route, String)>,
    /// seconds until they are tried again (0: trying)
    pub retry_in: u64,
    pub keys: Vec<KeyLayerView>,
}

impl MeView {
    /// What is on program and preview, once nothing is loading (None: not settled, or both black).
    pub fn on(&self) -> Option<super::pool::LastOn> {
        let on = (self.pgm.as_ref().map(|p| p.0.clone()), self.pvw.as_ref().map(|p| p.0.clone()));
        (self.loading.is_empty() && on != (None, None)).then_some(on)
    }
}

/// The ME's frames for the UI: triple-buffered (slots.rs; the slot's flag: it has a preview).
pub struct Frames {
    /// the ME's frame size
    pub width: i32,
    pub height: i32,
    /// the slot textures' size (the multiview's tile size)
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

/// An ME's frame size: its "width" / "height", else the size its outputs need (a DeckLink mode), else 1920x1080.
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

fn frame_size(c: &MeConfig, mut needed: impl Iterator<Item = (i32, i32)>) -> Result<(i32, i32), String> {
    let first = needed.next();
    if let Some(other) = needed.find(|s| Some(*s) != first) {
        return Err(format!("outputs need different frame sizes: {:?} and {:?}", first.unwrap(), other));
    }
    let (dw, dh) = first.unwrap_or((1920, 1080));
    Ok((c.width.unwrap_or(dw), c.height.unwrap_or(dh)))
}

/// Automix: beats between two takes, unless chosen.
const AUTOMIX_BEATS: u16 = 16;

/// Where a patch that is loading goes once it is ready.
#[derive(Clone, Copy, PartialEq)]
enum Dest {
    /// preview; `reloaded`: a save reloaded it (the multiview says so)
    Pvw { reloaded: bool },
    /// straight on air (hot cut, a save reloading the patch on air)
    Pgm,
    /// the source of downstream key k
    KeyLayer(usize),
    /// restart on take: a fresh copy of the patch on preview, waiting at its first frame for the take
    RestartCopy,
    /// the same for key k's source (while the key is off air)
    RestartCopyKey(usize),
}

impl Dest {
    /// a new load for the same place replaces the pending one
    fn same_place(self, o: Dest) -> bool {
        match (self, o) {
            (Dest::Pvw { .. }, Dest::Pvw { .. }) | (Dest::Pgm, Dest::Pgm) => true,
            (Dest::KeyLayer(a), Dest::KeyLayer(b)) | (Dest::RestartCopyKey(a), Dest::RestartCopyKey(b)) => a == b,
            (Dest::RestartCopy, Dest::RestartCopy) => true,
            _ => false,
        }
    }
}

/// A key layer (downstream key).
struct KeyLayer {
    src: Option<Arc<SceneThread>>,
    /// on air, or the state a running fade ends in
    on: bool,
    level: f64,
    /// (start, from, to, seconds)
    fade: Option<(Instant, f64, f64, f64)>,
    tie: bool,
    rate: f64,
    /// restart on take: a fresh copy of the source waiting at its first frame (see `Me::arm`)
    restart_copy: RestartCopy,
    /// going off with the patch's own out animation: (start, its outSeconds); the key stays up until it ends
    out: Option<(Instant, f64)>,
    /// the source's `onAir` variable as last set (1 while on air)
    air_var: bool,
    /// it has been on air since its source came: once off again and not armed, the source is unloaded
    aired: bool,
}

/// Restart on take: a fresh copy of a patch, loading in the background and then waiting at its first frame for
/// the take (PVW's patch, an off-air key's source).
#[derive(Default)]
struct RestartCopy {
    src: Option<Arc<SceneThread>>,
    /// the patch it was asked for
    patch: Option<String>,
}

/// What a take finds of a fresh copy.
enum Taken {
    /// loaded: started now, it replaces the running one
    Ready(Arc<SceneThread>),
    /// asked for, still loading
    NotYet,
    None,
}

impl RestartCopy {
    /// Asks for a fresh copy of `patch`; true when it was not asked for yet (then the caller loads it).
    fn want(&mut self, patch: &str) -> bool {
        if self.patch.as_deref() == Some(patch) {
            return false;
        }
        self.src = None;
        self.patch = Some(patch.to_string());
        true
    }

    fn clear(&mut self) {
        self.src = None;
        self.patch = None;
    }

    /// A loaded copy: kept when it is the one asked for.
    fn arrive(&mut self, s: Arc<SceneThread>) {
        if self.patch.as_deref() == Some(s.name.as_str()) {
            self.src = Some(s);
        }
    }

    /// The take of `patch`: its copy, started, if it is ready; nothing is asked for afterwards.
    fn take(&mut self, patch: &str) -> Taken {
        let asked = self.patch.take().is_some_and(|p| p == patch);
        match self.src.take().filter(|f| f.name == patch && f.status() == Status::Ready) {
            Some(f) => {
                f.start();
                Taken::Ready(f)
            }
            None if asked => Taken::NotYet,
            None => Taken::None,
        }
    }
}

impl Default for KeyLayer {
    fn default() -> KeyLayer {
        KeyLayer { src: None, on: false, level: 0.0, fade: None, tie: false, rate: 1.0, restart_copy: RestartCopy::default(), out: None, air_var: false, aired: false }
    }
}

impl KeyLayer {
    /// On / off at once (no out animation: a hard cut).
    fn cut(&mut self) {
        self.fade = None;
        self.out = None;
        self.on = !self.on;
        self.level = if self.on { 1.0 } else { 0.0 };
    }
    /// On / off over `secs`; going off, a patch with its own out animation plays it instead of the fade
    /// (`play_out`).
    fn auto(&mut self, secs: f64) {
        if self.play_out() {
            return;
        }
        if secs <= 0.0 {
            return self.cut();
        }
        self.out = None;
        self.on = !self.on;
        self.fade = Some((Instant::now(), self.level, if self.on { 1.0 } else { 0.0 }, secs));
    }
    /// A take with a tied key: cut, or its out animation when it goes off.
    fn take(&mut self) {
        if !self.play_out() {
            self.cut();
        }
    }
    /// Going off with the patch's own out animation: the patch sets the number variable `outSeconds`; its
    /// variable `onAir` goes to 0 now and the key is taken away once that time is over. false: on air not, or
    /// the patch has none.
    fn play_out(&mut self) -> bool {
        let Some((s, t)) = self.src.as_ref().filter(|_| self.on).and_then(|s| Some((s, s.out_seconds()?))) else { return false };
        s.set_var("onAir", 0.0);
        self.air_var = false;
        self.on = false;
        self.fade = None;
        self.level = 1.0;
        self.out = Some((Instant::now(), t));
        true
    }
    fn step(&mut self) {
        if self.on || self.level > 0.0 {
            self.aired = true;
        }
        if let Some((t, secs)) = self.out {
            if t.elapsed().as_secs_f64() >= secs {
                self.out = None;
                self.level = 0.0;
            }
        }
        if let Some((t, from, to, secs)) = self.fade {
            let p = t.elapsed().as_secs_f64() / secs;
            if p >= 1.0 {
                self.level = to;
                self.fade = None;
            } else {
                self.level = from + (to - from) * p;
            }
        }
        // off air again and disarmed: the key's patch stops (it would otherwise keep rendering, unseen)
        if self.aired && !self.on && self.level <= 0.0 && self.fade.is_none() && self.out.is_none() && !self.tie {
            self.aired = false;
            self.src = None;
            self.restart_copy.clear();
        }
    }
}

/// Field order = drop order: sources and targets before the context.
struct Me {
    pgm: Option<Arc<SceneThread>>,
    pvw: Option<Arc<SceneThread>>,
    /// restart on take: a fresh copy of the patch on preview, waiting at its first frame (`arm`)
    restart_copy: RestartCopy,
    /// render scales already asked for, per patch (a load that fails is not tried again every frame)
    rescaled: std::collections::HashSet<(String, super::scene_thread::RenderScale)>,
    keys: Vec<KeyLayer>,
    /// patches loading on their threads, and where they go
    loading: Vec<(Arc<SceneThread>, Dest)>,
    /// the program was saved in the editor while on air: loaded again once it is back on preview
    pgm_stale: bool,
    pool: Arc<Pool>,
    /// the pool's entries as of this frame
    entries: Arc<Vec<Scene>>,
    clock: Arc<Clock>,
    master: bool,
    reader: usize,
    /// the show clock's tick of this frame
    tick: Tick,
    group: ShareGroup,
    mixer: Mixer,
    /// (program target, preview target) per slot, made in this context, at the tile size
    slots: Vec<(RenderTarget, RenderTarget)>,
    /// the preview composed at the ME's size before it shrinks into its slot
    pvw_full: RenderTarget,
    frames: Arc<Frames>,
    /// the outputs (not the window) with their routes
    outputs: Vec<(Route, Box<dyn Output>)>,
    make_outputs: MakeOutputs,
    /// outputs that failed (while running or to open) and why; still routed here. A routing that keeps them does not
    /// reopen them, `retry_step` does
    down: Vec<(Route, String)>,
    reopen: Reopen,
    /// the output window failed: why, and when it is tried again
    window_down: Option<(String, Instant)>,
    /// a crash in this ME's own frame or commands: what and when (shown for CRASH_SHOWN)
    crashed: Option<(String, Instant)>,
    /// frames in a row that crashed
    crashes: u32,
    /// crashed patches already reported to the pool
    noted: Vec<String>,
    /// the patches whose frame is stuck (logged)
    stuck: Vec<String>,
    /// what the output window shows
    window_feed: FeedKey,
    /// the feeds besides PROGRAM, which is the context's framebuffer; made when an output needs one
    feed_targets: HashMap<FeedKey, RenderTarget>,
    /// the outputs that show the test image
    identify: super::identify::Identify,
    /// the ME's brightness 0..1 (everything it sends out; the layout keeps it)
    brightness: f64,
    /// the multiview slot this frame goes into
    slot: usize,
    name: String,
    gl: Context,
    width: i32,
    height: i32,
    sel: usize,
    auto: Option<Instant>,
    ftb_on: bool,
    ftb: f64,
    rate: f64,
    /// see BusView::reloaded
    reloaded_at: Option<Instant>,
    automix: Option<Automix>,
    /// the scenes automix had last
    recent: VecDeque<String>,
    started: Instant,
    log: Log,
    tag: String,
    view: Arc<Mutex<MeView>>,
    /// measured
    fps: f64,
    /// target when no output clocks the ME
    fps_cfg: f64,
    /// --fps (or the ME's "fps"): fps_cfg when no output has a clock
    fps_default: f64,
    frame: u64,
    /// an output (DeckLink) clocks the ME
    clocked: bool,
    window: Option<Arc<OutSurface>>,
    vsync: bool,
    /// how long the last swap of the output window took (long: it waited for the display)
    swap_ms: f64,
    /// the last frame waited for the display's refresh itself, not in the swap
    linked: bool,
    /// refreshes of the display that came without a new picture, since the last frame
    refreshes_missed: u32,
    swap_delay: SwapDelay,
    /// the longest a swap itself took in this second, ms
    swap_worst: f64,
    #[cfg(target_os = "macos")]
    link: Option<crate::display::Link>,
    /// no refreshes came: the link is tried again then
    #[cfg(target_os = "macos")]
    link_again: Option<Instant>,
    drops: timing::Drops,
    /// since the last second: frames the ME itself missed, and those of patches on air (with the last patch's name)
    skipped: u32,
    missed: u32,
    missed_by: Option<Arc<SceneThread>>,
    /// the sources on air and how many frames each had missed by now
    on_air: Vec<(*const SceneThread, u64)>,
    /// this frame's stages so far, the clock that marks them, the per-second sums
    times: Times,
    lap: Lap,
    stats: Stats,
    /// GPU time of the mix, the outputs and the multiview copy (None: not measurable here)
    gpu: Option<crate::gpu_timer::GpuTimers>,
}

impl Me {
    #[allow(clippy::too_many_arguments)]
    fn new(spec: MeSpec, group: ShareGroup, s: MeSettings, make_outputs: MakeOutputs, log: Log, view: Arc<Mutex<MeView>>, tag: String) -> Result<Me, String> {
        // the outputs first: a DeckLink mode decides the frame size
        let sinks: Vec<Route> = spec.routes.iter().filter(|r| r.sink != Sink::Window && r.on).cloned().collect();
        // the DeckLink ones together, each other one alone. One that does not open (a card another program uses, not
        // plugged in) is down, as if it had failed on air: the show starts without it, `retry_step` tries it again
        let (cards, others): (Vec<Route>, Vec<Route>) = sinks.into_iter().partition(is_card);
        let (mut outputs, mut down): (Vec<(Route, Box<dyn Output>)>, Vec<(Route, String)>) = (vec![], vec![]);
        for rs in std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|rs| !rs.is_empty()) {
            match make_outputs(&rs) {
                Ok(opened) => outputs.extend(rs.into_iter().zip(opened)),
                Err(e) => down.extend(rs.into_iter().map(|r| (r, e.clone()))),
            }
        }
        for (r, e) in &down {
            say(&log, format!("{}OUTPUT DOWN: {}: {} (the show starts without it; tried again every few seconds)", tag, super::route::describe(r), e));
        }
        let window_feed = spec.routes.iter().find(|r| r.sink == Sink::Window).map(feed_key).unwrap_or(PROGRAM);
        let (width, height) = frame_size(&spec.config, outputs.iter().filter_map(|(_, o)| o.size()))?;
        let gl = Context::new_shared(&group, width, height)?;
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
        let lap = Lap::default();
        let frames = Arc::new(Frames { width, height, tex_w, tex_h, textures, slots: Slots::default(), mark: lap.last() });
        let clocked = outputs.iter().any(|(_, o)| o.frame_rate().is_some());
        let fps = outputs.iter().find_map(|(_, o)| o.frame_rate()).unwrap_or(s.fps);
        let keys = spec.config.keys.unwrap_or(2);
        let entries = s.pool.entries();
        let mut b = Me {
            pgm: None,
            pvw: None,
            restart_copy: RestartCopy::default(),
            rescaled: Default::default(),
            keys: (0..keys).map(|_| KeyLayer::default()).collect(),
            loading: vec![],
            pgm_stale: false,
            pool: s.pool,
            entries,
            clock: s.clock,
            master: s.master,
            reader: s.reader,
            tick: Tick::default(),
            group,
            mixer,
            slots,
            pvw_full,
            frames,
            outputs,
            make_outputs,
            down,
            reopen: Reopen::default(),
            window_down: None,
            crashed: None,
            crashes: 0,
            noted: vec![],
            stuck: vec![],
            window_feed,
            feed_targets: HashMap::new(),
            identify: Default::default(),
            brightness: 1.0,
            slot: 0,
            name: spec.name.clone(),
            fps_default: s.fps,
            gl,
            width,
            height,
            sel: 0,
            auto: None,
            ftb_on: false,
            ftb: 0.0,
            rate: s.rate,
            reloaded_at: None,
            automix: s.automix.then(|| Automix::new(AUTOMIX_BEATS, false)),
            recent: Default::default(),
            started: Instant::now(),
            log,
            tag,
            view,
            fps: 0.0,
            fps_cfg: fps,
            frame: 0,
            clocked,
            window: None,
            vsync: s.vsync,
            swap_ms: 0.0,
            linked: false,
            refreshes_missed: 0,
            swap_delay: SwapDelay::default(),
            swap_worst: 0.0,
            #[cfg(target_os = "macos")]
            link: None,
            #[cfg(target_os = "macos")]
            link_again: None,
            drops: Default::default(),
            skipped: 0,
            missed: 0,
            missed_by: None,
            on_air: vec![],
            times: Times::default(),
            lap,
            stats: Stats::default(),
            gpu: None,
        };
        b.gpu = crate::gpu_timer::GpuTimers::new(&b.gl, GPU_STAGES.len());
        b.say(format!("{}x{} on {}", width, height, b.gl.gl.string(gl::RENDERER)));
        b.power_up();
        Ok(b)
    }

    /// Program and preview as they were when the show last ran. The first time (or if those patches are gone): black
    /// on program, the first scene on preview. Keys and FTB start off.
    fn power_up(&mut self) {
        if let Some((pgm, pvw)) = self.pool.last_on(&self.name) {
            // the program first: it lands first, so a patch on both is one running copy
            for (id, dest) in [(pgm, Dest::Pgm), (pvw, Dest::Pvw { reloaded: false })] {
                if let Some(i) = id.and_then(|id| self.index_of(&id)) {
                    self.load(i, dest, false);
                }
            }
        }
        if self.loading.is_empty() {
            self.cue(self.entries.iter().position(|e| !super::pool::key_by_name(&e.name)).unwrap_or(0));
        }
    }

    fn say(&self, s: impl Into<String>) {
        say(&self.log, format!("{}{}", self.tag, s.into()));
    }

    fn run(&mut self, rx: Receiver<Cmd>) {
        let mut last = Instant::now();
        let mut next = Instant::now();
        'run: loop {
            self.times = Times::default();
            // the show clock: the master advances it, a follower waits for its next tick (in time with the master)
            let period = 1.0 / self.fps_cfg.max(1.0);
            self.tick = if self.master {
                self.clock.advance(Duration::from_secs_f64(period))
            } else {
                self.clock.wait_after(self.tick.n, Duration::from_secs_f64(period))
            };
            self.lap.mark(&mut self.times, Stage::Clock);
            self.entries = self.pool.entries();
            let guard = self.gl.turn();
            self.lap.mark(&mut self.times, Stage::Turn);
            match catch(|| self.commands(&rx)) {
                Ok(true) => break 'run,
                Ok(false) => {}
                Err(e) => self.crash(e),
            }
            let dt = last.elapsed().as_secs_f64();
            last = Instant::now();
            // stutter: a frame later than 1.5 periods (after the first second: loading the first patch)
            let pace = self.pace();
            // where the display's refreshes are known, those that came without a new picture are what counts
            let missed = std::mem::take(&mut self.refreshes_missed);
            let missed = if self.linked { missed } else if dt > 1.5 * pace { ((dt / pace).round() as u32).saturating_sub(1).max(1) } else { 0 };
            let late = self.frame > 0 && missed > 0 && self.started.elapsed().as_secs_f64() > 1.0;
            if late {
                self.skipped += missed;
            }
            let res = match catch(|| self.frame(dt)) {
                Ok(r) => {
                    self.crashes = 0;
                    r
                }
                Err(e) => {
                    self.crashes += 1;
                    self.crash(e.clone());
                    // no output paced this frame
                    std::thread::sleep(Duration::from_secs_f64(period));
                    if self.crashes < MAX_CRASHES { Ok(()) } else { Err(e) }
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
                break 'run;
            }
            self.publish_view();
            // pacing: DeckLink's clock, or the output window's vsync (its swap waited), else the frame rate; a
            // follower waits for the clock's next tick instead
            if !self.master || self.clocked || self.vsynced() {
                next = Instant::now();
            } else {
                next += Duration::from_secs_f64(period);
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                } else if now - next > Duration::from_secs_f64(period) {
                    // too far behind: start over instead of rushing frames
                    next = now;
                }
            }
            self.lap.mark(&mut self.times, Stage::Pace);
            if let Some(w) = self.stats.end_frame(&self.times, (dt * 1000.0) as f32, late) {
                self.fps = w.fps as f64;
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
                let n = std::mem::take(&mut self.skipped) + std::mem::take(&mut self.missed);
                let cause = if n > 0 { self.drop_cause(&w) } else { String::new() };
                self.drops.add(Instant::now(), n, cause);
                self.missed_by = None;
                self.swap_worst = 0.0;
                let mut v = self.view.lock().unwrap();
                v.timing = Some(w);
                v.drops = self.drops.clone();
                drop(v);
                self.publish_costs();
            }
        }
        // the sources first (their threads need GL turns to free their objects), then this context's
        drop(self.pgm.take());
        drop(self.pvw.take());
        for d in self.keys.iter_mut() {
            drop(d.src.take());
        }
        self.loading.clear();
        super::scene_thread::join_orphans();
        let _turn = self.gl.turn();
        if let Some(t) = self.gpu.as_mut() {
            t.delete();
        }
        for (_, o) in self.outputs.iter_mut() {
            o.close(&self.gl);
        }
        self.reopen.settle();
        laterna_core::output::join_retired();
        self.identify.clear(&self.gl.gl);
        for (_, t) in self.feed_targets.drain() {
            t.delete(&self.gl.gl);
        }
        self.frames.slots.delete(&self.gl.gl);
        for (a, b) in self.slots.drain(..) {
            a.delete(&self.gl.gl);
            b.delete(&self.gl.gl);
        }
        self.pvw_full.delete(&self.gl.gl);
        self.mixer.delete(&self.gl.gl);
    }

    /// The commands waiting, and automix's next move; true: quit.
    fn commands(&mut self, rx: &Receiver<Cmd>) -> bool {
        for c in rx.try_iter() {
            let c = match c {
                Cmd::ActOn(id, a) => match self.index_of(&id) {
                    Some(i) => Cmd::Act(a.with_index(i)),
                    None => {
                        self.say(format!("{}: no such patch (rescanned?)", id));
                        continue;
                    }
                },
                c => c,
            };
            match c {
                Cmd::Act(a) => {
                    if let Some(m) = &mut self.automix {
                        match a {
                            Action::Cut | Action::Auto | Action::Program(_) => m.operator_took(),
                            Action::Cue | Action::CueIndex(_) => m.operator_cued(),
                            _ => {}
                        }
                    }
                    self.act(a)
                }
                // resolved above
                Cmd::ActOn(..) => {}
                Cmd::Saved(name) => self.reload_saved(&name),
                Cmd::Edit { patch, param, value, on_air } => self.edit_value(&patch, &param, value, on_air),
                Cmd::Fps(fps) => {
                    self.fps_default = fps;
                    if !self.clocked {
                        self.fps_cfg = fps;
                    }
                }
                Cmd::Window(w) => {
                    if w.is_none() {
                        // the window's surface is no longer this context's
                        self.gl.make_current_surfaceless();
                    }
                    self.window = w;
                    self.window_down = None;
                    self.linked = false;
                    self.swap_delay = SwapDelay::default();
                    #[cfg(target_os = "macos")]
                    {
                        self.link = None;
                        self.link_again = None;
                    }
                }
                Cmd::Route(routes, phase, ack) => {
                    let _ = ack.send(self.reroute(&routes, phase));
                }
                Cmd::Identify(asked) => {
                    let mine = asked.into_iter().filter(|a| a.route.me == self.name).collect();
                    if let Err(e) = self.identify.set(&self.gl.gl, mine, (self.width, self.height), self.fps_cfg) {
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

    /// The ME's own code crashed: it goes on with the next frame, the page shows it for a while.
    fn crash(&mut self, e: String) {
        if self.crashes <= 1 {
            self.say(format!("{} (the ME goes on)", e));
        }
        self.crashed = Some((e, Instant::now()));
    }

    /// What is wrong now (BusView::warnings); a patch that crashed is noted in the pool once (its button's dot).
    fn warnings(&mut self) -> Vec<String> {
        let mut crashed: Vec<(String, String)> = vec![];
        let mut stuck: Vec<String> = vec![];
        for s in [&self.pgm, &self.pvw].into_iter().flatten().chain(self.keys.iter().filter_map(|d| d.src.as_ref())) {
            if let Some(e) = s.error().filter(|_| !crashed.iter().any(|(n, _)| *n == s.name)) {
                crashed.push((s.name.clone(), e));
            }
            if s.stuck() && !stuck.contains(&s.name) {
                stuck.push(s.name.clone());
            }
        }
        for (n, e) in crashed.iter().filter(|(n, _)| !self.noted.contains(n)) {
            self.pool.set_note(n, Some(e.clone()));
        }
        self.noted = crashed.iter().map(|(n, _)| n.clone()).collect();
        for n in stuck.iter().filter(|n| !self.stuck.contains(n)) {
            self.say(format!("{}: hangs (a frame takes more than 3 s; its last frame stays, cue it again for a new copy)", n));
        }
        for n in self.stuck.iter().filter(|n| !stuck.contains(n)) {
            self.say(format!("{}: no longer hangs", n));
        }
        self.stuck = stuck;
        let mut v: Vec<String> = self.down.iter().map(|(r, e)| format!("OUTPUT DOWN: {}: {}", super::route::describe(r), e)).collect();
        v.extend(self.window_down.iter().map(|(e, _)| format!("OUTPUT DOWN: window: {} (tried again every second)", e)));
        v.extend(self.window.as_ref().and_then(|w| w.advice.lock().unwrap().clone()).map(|a| format!("output display: {}", a)));
        v.extend(crashed.into_iter().map(|(n, e)| format!("{}: {}; its last frame stays, cue it again for a new copy", n, e)));
        v.extend(self.stuck.iter().map(|n| format!("{}: hangs; its last frame stays, cue it again for a new copy", n)));
        self.crashed.take_if(|(_, t)| t.elapsed() > CRASH_SHOWN);
        v.extend(self.crashed.iter().map(|(e, _)| format!("the ME itself {}", e)));
        v
    }

    /// The sources' cost of the last second to the pool (the page shows it on their buttons).
    /// The output window's display sets this ME's pace (its swap waits for the refresh).
    fn vsynced(&self) -> bool {
        self.master && self.window.is_some() && self.vsync && !self.clocked && (self.linked || self.swap_ms > 2.0)
    }

    /// Seconds from one frame to the next: the display's refreshes if its window sets the pace, else the show's rate.
    fn pace(&self) -> f64 {
        match &self.window {
            Some(w) if w.hz() > 0.0 && self.vsynced() => w.interval(self.fps_cfg) as f64 / w.hz(),
            _ => 1.0 / self.fps_cfg.max(1.0),
        }
    }

    /// Counts the frames that patches on air did not get to since the ME's last frame.
    fn count_missed(&mut self) {
        let keys = self.keys.iter().filter(|d| d.level > 0.0).filter_map(|d| d.src.as_ref());
        let pvw = self.pvw.as_ref().filter(|_| self.auto.is_some());
        let mut now: Vec<(*const SceneThread, u64)> = vec![];
        for s in self.pgm.iter().chain(pvw).chain(keys) {
            let (p, n) = (Arc::as_ptr(s), s.missed());
            if now.iter().any(|(q, _)| *q == p) {
                continue;
            }
            // one that just went on air starts counting here
            let new = self.on_air.iter().find(|(q, _)| *q == p).map_or(0, |(_, m)| n.saturating_sub(*m));
            if new > 0 {
                self.missed += new as u32;
                self.missed_by = Some(s.clone());
            }
            now.push((p, n));
        }
        self.on_air = now;
    }

    /// Where the last second's drops came from, as far as it is known.
    fn drop_cause(&self, w: &timing::Second) -> String {
        let pace = (self.pace() * 1000.0) as f32;
        // a patch on air that alone fills the GPU
        let air = self.missed_by.iter().chain(&self.pgm).chain(self.keys.iter().filter(|d| d.level > 0.0).filter_map(|d| d.src.as_ref()));
        if let Some((s, ms)) = air.filter_map(|s| s.cost().and_then(|c| c.gpu_ms.filter(|g| *g > c.mean_ms)).map(|g| (s, g))).find(|(_, ms)| *ms > 0.8 * pace) {
            return format!("{} needs {:.0} ms of GPU, a frame has {:.0}", s.name, ms, pace);
        }
        if let Some(s) = &self.missed_by {
            return match s.cost() {
                Some(c) if c.max_ms > pace && c.waits() => format!("{} took up to {:.0} ms, a frame has {:.0}; it computes {:.1} ms, the rest is waiting for the graphics driver", s.name, c.max_ms, pace, c.cpu_ms),
                Some(c) if c.max_ms > pace => format!("{} took up to {:.0} ms, a frame has {:.0}", s.name, c.max_ms, pace),
                _ => format!("{} was not done in time", s.name),
            };
        }
        let work = w.worst.work() - if self.clocked { w.worst.get(Stage::Outputs) } else { 0.0 };
        if work > pace {
            let most = Stage::ALL.into_iter().filter(|s| !s.idle()).max_by(|a, b| w.worst.get(*a).total_cmp(&w.worst.get(*b))).unwrap();
            return format!("the mixer took {:.0} ms ({}), a frame has {:.0}", work, most.name(), pace);
        }
        if self.swap_worst > 4.0 {
            return format!("not the patch or the mixer: handing a frame to the display took up to {:.0} ms", self.swap_worst);
        }
        format!("not the patch or the mixer: the GPU, {} or the system", if self.window.is_some() { "the display" } else { "an output" })
    }

    fn publish_costs(&self) {
        for s in [&self.pgm, &self.pvw].into_iter().flatten().chain(self.keys.iter().filter_map(|d| d.src.as_ref())) {
            if let Some(c) = s.cost() {
                self.pool.set_cost(&s.name, c);
            }
        }
    }

    fn publish_view(&mut self) {
        let warnings = self.warnings();
        let mix = self.auto.map(|t| (t.elapsed().as_secs_f64() / self.rate.max(1e-6)).min(1.0));
        let mut v = self.view.lock().unwrap();
        v.sel = self.sel;
        v.pgm = self.pgm.as_ref().map(|s| (s.name.clone(), s.ms()));
        v.pvw = self.pvw.as_ref().map(|s| (s.name.clone(), s.ms(), s.held()));
        v.loading = self.loading.iter().map(|(s, _)| s.name.clone()).collect();
        v.mix = mix;
        v.rate = self.rate;
        v.ftb = self.ftb;
        v.ftb_on = self.ftb_on;
        v.brightness = self.brightness;
        v.automix = self.automix.as_ref().map_or(0, |m| m.every);
        v.fps = self.fps;
        v.target_fps = self.fps_cfg;
        v.wrong_hz = self.window.as_ref().map(|w| w.hz()).filter(|hz| *hz > 0.0 && !self.clocked && crate::display::refreshes(*hz, self.fps_cfg).is_none());
        v.reloaded = self.reloaded_at;
        v.pace_ms = self.pace() * 1000.0;
        v.clocked = self.clocked;
        // a window that sets the pace itself is even at any rate
        v.uneven_hz = self.window.as_ref().map(|w| w.hz()).filter(|hz| *hz > 0.0 && !self.vsynced() && crate::display::refreshes(*hz, self.fps_cfg).is_none());
        v.warnings = warnings;
        if v.down != self.down {
            v.down = self.down.clone();
        }
        v.retry_in = self.reopen.seconds();
        v.keys = self.keys.iter().map(|d| KeyLayerView { src: d.src.as_ref().map(|s| s.name.clone()), on: d.on, level: d.level, tie: d.tie, rate: d.rate }).collect();
    }

    /// Gets patch `i` for `dest` (replacing a load for the same place): the source another ME of this size runs,
    /// or a new one loading on its own thread (`fresh`: always a new one, to wait at its first frame again).
    fn load(&mut self, i: usize, dest: Dest, fresh: bool) {
        let e = self.entries[i].clone();
        // restart on take: the fresh copy waits at its first frame until the take
        let held = matches!(dest, Dest::RestartCopy | Dest::RestartCopyKey(_));
        self.loading.retain(|(_, d)| !d.same_place(dest));
        match self.pool.source(&e, (self.width, self.height), fresh, held, self.group, self.log.clone(), self.tag.clone()) {
            Ok(s) => self.loading.push((s, dest)),
            Err(err) => self.say(format!("{}: {}", e.id, err)),
        }
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    /// Loads that finished: to their place (a PVW one waits while AUTO takes the preview on air).
    fn land(&mut self) {
        let mut k = 0;
        while k < self.loading.len() {
            let status = self.loading[k].0.status();
            if status == Status::Loading || (status == Status::Ready && self.auto.is_some() && matches!(self.loading[k].1, Dest::Pvw { .. } | Dest::Pgm)) {
                k += 1;
                continue;
            }
            let (s, dest) = self.loading.remove(k);
            if let Status::Failed(err) = status {
                self.say(format!("{}: {}", s.name, err));
                self.pool.set_note(&s.name, Some(err));
                continue;
            }
            self.pool.set_note(&s.name, s.load_note());
            match dest {
                Dest::Pvw { reloaded } => {
                    if runs(&self.pgm, &s.name) {
                        // went on air meanwhile; with nothing on preview it is on both
                        if self.pvw.is_none() {
                            self.pvw = self.pgm.clone();
                        }
                        continue;
                    }
                    if reloaded {
                        self.reloaded_at = Some(Instant::now());
                    }
                    self.pvw = Some(s);
                }
                Dest::Pgm => {
                    if s.held() {
                        s.start();
                    }
                    let name = s.name.clone();
                    self.pgm = Some(s);
                    self.pgm_stale = false;
                    self.say(format!("on air: {}", name));
                }
                Dest::KeyLayer(k) => {
                    let name = s.name.clone();
                    self.keys[k].src = Some(s);
                    self.keys[k].air_var = false;
                    self.say(format!("KEY {}: {}", k + 1, name));
                }
                Dest::RestartCopy => {
                    if self.pvw.as_ref().is_some_and(|p| p.name == s.name) {
                        self.restart_copy.arrive(s);
                    }
                }
                Dest::RestartCopyKey(k) => {
                    let d = &mut self.keys[k];
                    if !d.on && d.src.as_ref().is_some_and(|p| p.name == s.name) {
                        d.restart_copy.arrive(s);
                    }
                }
            }
        }
    }

    /// The PVW row: the patch replaces what is cued once it is loaded (not during AUTO, the cued patch is going on air).
    fn cue(&mut self, i: usize) {
        if i >= self.entries.len() {
            return;
        }
        if self.auto.is_some() {
            return self.say("AUTO in progress: cue after the transition");
        }
        let name = self.entries[i].id.clone();
        if runs(&self.pvw, &name) || self.loading.iter().any(|(s, d)| s.name == name && matches!(d, Dest::Pvw { .. })) {
            return;
        }
        // as on an ATEM, the patch on air can be on preview too: the same running copy (restart on take arms a
        // fresh one for the next take)
        if runs(&self.pgm, &name) {
            self.loading.retain(|(_, d)| !matches!(d, Dest::Pvw { .. }));
            self.pvw = self.pgm.clone();
            return self.say(format!("cued: {} (also on air)", name));
        }
        self.load(i, Dest::Pvw { reloaded: false }, false);
    }

    /// The PGM row: patch `i` straight on air (a hot cut, once loaded). PVW stays, unless `i` is the cued patch: then it is a CUT.
    fn program(&mut self, i: usize) {
        let name = self.entries[i].id.clone();
        if self.auto.is_some() {
            return self.say("AUTO in progress");
        }
        if runs(&self.pgm, &name) {
            return;
        }
        // as on an ATEM, a PGM button changes only the program (no tied keys, preview stays); the patch on
        // preview goes on air as it is (restart on take: its fresh copy), and stays on preview too
        if runs(&self.pvw, &name) {
            self.take_fresh();
            self.pgm = self.pvw.clone();
            self.pgm_stale = false;
            return self.say(format!("on air: {}", name));
        }
        self.load(i, Dest::Pgm, false);
    }

    /// Restart on take: the fresh copy of the patch on preview replaces it, starting now (its animation plays from
    /// the start). Before a take.
    fn take_fresh(&mut self) {
        let Some(name) = self.pvw.as_ref().map(|p| p.name.clone()) else { return };
        match self.restart_copy.take(&name) {
            Taken::Ready(f) => self.pvw = Some(f),
            Taken::NotYet => self.say(format!("{}: its fresh copy is not loaded yet, it goes on air as it runs", name)),
            Taken::None => {}
        }
        if let Some(s) = self.pvw.as_ref().filter(|s| s.held()) {
            s.start();
        }
    }

    /// Restart on take: a fresh copy of the patch on preview (when it restarts on take), and of each key's source
    /// while the key is off air, loads in the background and waits at its first frame; the take puts it on air
    /// (`take_fresh`, `start_keys`). Preview shows the patch running meanwhile. Once a frame.
    fn arm(&mut self) {
        let restarts = |b: &Me, s: &Option<Arc<SceneThread>>| s.as_ref().and_then(|s| b.index_of(&s.name)).filter(|&i| b.pool.restart(&b.entries[i]));
        if self.auto.is_none() {
            match restarts(self, &self.pvw) {
                Some(i) => {
                    if self.restart_copy.want(&self.entries[i].id) {
                        self.load(i, Dest::RestartCopy, true);
                    }
                }
                None => {
                    self.restart_copy.clear();
                    self.loading.retain(|(_, d)| *d != Dest::RestartCopy);
                }
            }
        }
        for k in 0..self.keys.len() {
            let d = &self.keys[k];
            let want = if d.on || d.fade.is_some() { None } else { restarts(self, &d.src) };
            match want {
                Some(i) => {
                    let name = self.entries[i].id.clone();
                    if self.keys[k].restart_copy.want(&name) {
                        self.load(i, Dest::RestartCopyKey(k), true);
                    }
                }
                None if !self.keys[k].on => {
                    self.keys[k].restart_copy.clear();
                    self.loading.retain(|(_, d)| *d != Dest::RestartCopyKey(k));
                }
                None => {}
            }
        }
    }

    /// A patch whose render scale changed (setup, ⚙) is loaded again at that size where it is; a waiting fresh copy
    /// is made again. Once a frame.
    fn rescale(&mut self) {
        let stale = |b: &Me, s: &Option<Arc<SceneThread>>| s.as_ref().filter(|s| s.scale != b.pool.scale(&s.name)).map(|s| (s.name.clone(), b.pool.scale(&s.name)));
        // only what is wanted now counts as asked for (half, full, half again: loaded again)
        let pool = self.pool.clone();
        self.rescaled.retain(|(n, sc)| pool.scale(n) == *sc);
        let mut todo: Vec<(String, super::scene_thread::RenderScale, Dest)> = vec![];
        if let Some((n, sc)) = stale(self, &self.pgm) {
            todo.push((n, sc, Dest::Pgm));
        }
        if let Some((n, sc)) = stale(self, &self.pvw) {
            todo.push((n, sc, Dest::Pvw { reloaded: false }));
        }
        for k in 0..self.keys.len() {
            if let Some((n, sc)) = stale(self, &self.keys[k].src) {
                todo.push((n, sc, Dest::KeyLayer(k)));
            }
            if stale(self, &self.keys[k].restart_copy.src).is_some() {
                self.keys[k].restart_copy.clear();
            }
        }
        if stale(self, &self.restart_copy.src).is_some() {
            self.restart_copy.clear();
        }
        for (name, sc, dest) in todo {
            let busy = self.auto.is_some() || self.loading.iter().any(|(_, d)| d.same_place(dest));
            let Some(i) = self.index_of(&name) else { continue };
            if busy || !self.rescaled.insert((name.clone(), sc)) {
                continue;
            }
            self.say(format!("{}: rendering at {}", name, match sc.div { 1 => "full size", 2 => "half size", _ => "a quarter of the size" }));
            self.load(i, dest, false);
        }
    }

    /// The take: PVW becomes PGM (a patch that restarts on take as its fresh copy). A tied key went with it: its
    /// tie is used up.
    fn swap(&mut self) {
        self.take_fresh();
        for d in self.keys.iter_mut() {
            d.tie = false;
        }
        std::mem::swap(&mut self.pgm, &mut self.pvw);
        let stale = std::mem::take(&mut self.pgm_stale);
        self.auto = None;
        let name = |s: &Option<Arc<SceneThread>>| s.as_ref().map_or("black".to_string(), |s| s.name.clone());
        self.say(format!("on air: {} (preview: {})", name(&self.pgm), name(&self.pvw)));
        // the patch that went off air runs on, on preview (restart on take: `arm` loads its next fresh copy);
        // saved in the editor while it was on air: loaded again (unless something was cued)
        let name = self.pvw.as_ref().map(|s| s.name.clone()).filter(|_| stale);
        if let Some(name) = name {
            let cued = self.loading.iter().any(|(_, d)| matches!(d, Dest::Pvw { .. }));
            if let (Some(i), false) = (self.index_of(&name), cued) {
                self.say(format!("{}: saved while on air, reloading on preview", name));
                self.load(i, Dest::Pvw { reloaded: true }, true);
            }
        }
    }

    /// A value edited in the editor, in the copies of `patch` on this ME: preview, the fresh copies waiting for a
    /// take, keys off air; PGM and keys on air only with `on_air`.
    fn edit_value(&mut self, patch: &str, param: &str, value: serde_json::Value, on_air: bool) {
        let mut targets: Vec<&Arc<SceneThread>> = vec![];
        targets.extend(self.pvw.iter().chain(self.restart_copy.src.iter()));
        if on_air {
            targets.extend(self.pgm.iter());
        }
        for d in &self.keys {
            if on_air || !(d.on || d.level > 0.0) {
                targets.extend(d.src.iter());
            }
            targets.extend(d.restart_copy.src.iter());
        }
        for s in targets.into_iter().filter(|s| s.name == patch) {
            s.set_param(param, value.clone());
        }
    }

    /// A patch saved in the editor: reloaded where it is on preview (and on air when `pgm_too`).
    fn reload_saved(&mut self, name: &str) {
        let (name, pgm_too) = match name.strip_prefix("pgm:") {
            Some(n) => (n, true),
            None => (name, false),
        };
        if self.index_of(name).is_none() && self.pool.rescan().is_ok() {
            self.entries = self.pool.entries();
        }
        let Some(i) = self.index_of(name) else { return };
        for k in 0..self.keys.len() {
            if self.keys[k].src.as_ref().is_some_and(|s| s.name == name) {
                self.say(format!("saved {}: reloading on KEY {}", name, k + 1));
                self.load(i, Dest::KeyLayer(k), false);
            }
        }
        let on_pvw = self.pvw.as_ref().is_some_and(|s| s.name == name);
        let on_pgm = self.pgm.as_ref().is_some_and(|s| s.name == name);
        if on_pgm && (!pgm_too || self.auto.is_some()) {
            self.pgm_stale = true;
            self.say(format!("saved {} (on air: not reloaded now, but when it goes back to preview)", name));
        } else if on_pgm {
            self.say(format!("saved {}: reloading on air", name));
            self.load(i, Dest::Pgm, false);
        }
        if on_pvw && self.auto.is_none() {
            self.say(format!("saved {}: reloading on preview", name));
            self.load(i, Dest::Pvw { reloaded: true }, false);
        } else if !on_pgm && !self.keys.iter().any(|d| d.src.as_ref().is_some_and(|s| s.name == name)) {
            self.say(format!("saved {}", name));
        }
    }

    fn act(&mut self, a: Action) {
        let n = self.entries.len();
        match a {
            Action::Up => self.sel = (self.sel + n - 1) % n.max(1),
            Action::Down => self.sel = (self.sel + 1) % n.max(1),
            Action::Select(i) => self.sel = i.min(n.saturating_sub(1)),
            Action::Cue => self.cue(self.sel),
            Action::CueIndex(i) => {
                if i < n {
                    self.sel = i;
                    self.cue(i);
                }
            }
            Action::Program(i) => {
                if i < n {
                    self.sel = i;
                    self.program(i);
                }
            }
            Action::Cut => {
                if self.auto.is_some() {
                    // the running AUTO ends at once (its tied keys too)
                    self.say("CUT");
                    for d in self.keys.iter_mut().filter(|d| d.tie && d.fade.is_some()) {
                        d.fade = None;
                        d.level = if d.on { 1.0 } else { 0.0 };
                    }
                    self.swap();
                } else if self.pvw.is_some() || self.tied() {
                    self.say("CUT");
                    self.cut_tied();
                    if self.pvw.is_some() {
                        self.swap();
                    }
                }
            }
            Action::Auto => {
                if self.auto.is_none() && (self.pvw.is_some() || self.tied()) {
                    if self.rate <= 0.0 {
                        self.cut_tied();
                        if self.pvw.is_some() {
                            self.swap();
                        }
                    } else {
                        self.say(format!("AUTO {:.2} s", self.rate));
                        let rate = self.rate;
                        for d in self.keys.iter_mut().filter(|d| d.tie) {
                            d.auto(rate);
                        }
                        self.start_keys();
                        if self.pvw.is_some() {
                            self.take_fresh();
                            self.auto = Some(Instant::now());
                        } else {
                            // only keys: their tie is used up now (with a PVW take: when it ends)
                            self.keys.iter_mut().for_each(|d| d.tie = false);
                        }
                    }
                }
            }
            Action::KeyArm(k, i) if k < self.keys.len() && i < n => {
                // the key's source: armed for the next take (tapped again: disarmed)
                let name = self.entries[i].id.clone();
                let loading = self.loading.iter().any(|(s, d)| *d == Dest::KeyLayer(k) && s.name == name);
                if loading || runs(&self.keys[k].src, &name) {
                    self.keys[k].tie = !self.keys[k].tie;
                } else {
                    // a new copy of the key's crashed patch comes where the old one is: armed or not as before
                    let again = self.keys[k].src.as_ref().is_some_and(|s| s.name == name);
                    self.load(i, Dest::KeyLayer(k), false);
                    self.keys[k].tie |= !again;
                }
            }
            Action::KeySource(k, i) if k < self.keys.len() && i < n => {
                let name = &self.entries[i].id;
                let same = runs(&self.keys[k].src, name);
                if !same && !self.loading.iter().any(|(s, d)| *d == Dest::KeyLayer(k) && &s.name == name) {
                    self.load(i, Dest::KeyLayer(k), false);
                }
            }
            Action::KeyCut(k) if k < self.keys.len() => {
                self.keys[k].cut();
                self.keys[k].tie = false;
                self.start_keys();
                self.say(format!("KEY {} {}", k + 1, if self.keys[k].on { "on air" } else { "off" }));
            }
            Action::KeyAuto(k) if k < self.keys.len() => {
                let d = &mut self.keys[k];
                if d.fade.is_none() {
                    d.auto(d.rate);
                    d.tie = false;
                    self.start_keys();
                    self.say(format!("KEY {} AUTO {:.2} s ({})", k + 1, self.keys[k].rate, if self.keys[k].on { "on" } else { "off" }));
                }
            }
            Action::KeyTie(k) if k < self.keys.len() => self.keys[k].tie = !self.keys[k].tie,
            Action::KeyRate(k, up) if k < self.keys.len() => {
                let d = &mut self.keys[k];
                d.rate = if up { (d.rate + 0.25).min(10.0) } else { (d.rate - 0.25).max(0.0) };
            }
            Action::Brightness(b) => self.brightness = (b as f64).clamp(0.0, 1.0),
            Action::Ftb => {
                self.ftb_on = !self.ftb_on;
                self.say(if self.ftb_on { "FTB: to black" } else { "FTB: back" });
            }
            Action::RateUp => self.rate = (self.rate + 0.25).min(10.0),
            Action::RateDown => self.rate = (self.rate - 0.25).max(0.0),
            Action::Rescan => {
                let cur = self.entries.get(self.sel).map(|e| e.id.clone());
                match self.pool.rescan() {
                    Ok(n) => {
                        self.entries = self.pool.entries();
                        self.sel = cur.and_then(|c| self.index_of(&c)).unwrap_or(0);
                        self.say(format!("{} patches", n));
                    }
                    Err(e) => self.say(e),
                }
            }
            Action::Automix(every) => {
                let every = every.unwrap_or(if self.automix.is_some() { 0 } else { AUTOMIX_BEATS });
                match &mut self.automix {
                    _ if every == 0 => self.automix = None,
                    Some(m) => m.every = every,
                    None => self.automix = Some(Automix::new(every, self.pvw.is_some())),
                }
                self.say(if every == 0 { "automix off".to_string() } else { format!("automix: another scene every {} beats", every) });
            }
            // UI actions
            _ => {}
        }
    }

    /// Keys going on air: a source that restarts on take as its fresh copy, starting now.
    fn start_keys(&mut self) {
        for d in self.keys.iter_mut().filter(|d| d.on) {
            if let Some(name) = d.src.as_ref().map(|s| s.name.clone()) {
                if let Taken::Ready(f) = d.restart_copy.take(&name) {
                    d.src = Some(f);
                }
            }
            d.restart_copy.clear();
            if let Some(s) = d.src.as_ref().filter(|s| s.held()) {
                s.start();
            }
            // `onAir` back to 1 (it was 0 after an out animation; a fresh copy has the patch's own value)
            if !d.air_var {
                if let Some(s) = d.src.as_ref() {
                    s.set_var("onAir", 1.0);
                }
                d.air_var = true;
            }
        }
    }

    /// A downstream key is tied to the next take.
    fn tied(&self) -> bool {
        self.keys.iter().any(|d| d.tie)
    }

    /// A CUT: the tied downstream keys go on or off with it (their tie used up; going off with their out
    /// animation if they have one).
    fn cut_tied(&mut self) {
        for d in self.keys.iter_mut().filter(|d| d.tie) {
            d.take();
            d.tie = false;
        }
        self.start_keys();
    }

    /// What automix does now, if it is on and it is time.
    fn automix_step(&mut self) -> Option<Action> {
        let mut m = self.automix.take()?;
        let now = self.pool.beat.now(self.pool.beat.time());
        let loading = self.loading.iter().any(|(_, d)| matches!(d, Dest::Pvw { .. }));
        let other = self.pvw.as_ref().is_some_and(|v| self.pgm.as_ref().is_none_or(|g| g.name != v.name));
        let sees = Sees {
            beat: now.beat.map(|b| (b, now.bpm)),
            secs: self.started.elapsed().as_secs_f64(),
            hits: now.hits[0].0,
            ready: other && !loading,
            empty: self.pgm.is_none(),
            busy: self.auto.is_some(),
            rate: self.rate,
        };
        let act = match m.step(sees) {
            Some(Move::Cue) => self.another_scene(m.takes).map(Action::CueIndex),
            Some(Move::Cut) => Some(Action::Cut),
            Some(Move::Auto) => Some(Action::Auto),
            None => None,
        };
        self.automix = Some(m);
        act
    }

    /// A random scene for automix: one with a PVW button on this ME, none of the last few.
    fn another_scene(&mut self, n: usize) -> Option<usize> {
        let layout = self.pool.layout();
        if let Some(p) = &self.pgm {
            self.recent.push_back(p.name.clone());
        }
        let mut of: Vec<usize> = (0..self.entries.len()).filter(|&i| super::layers::visible(&layout, &self.name, "pvw", &self.entries[i])).collect();
        while self.recent.len() > 4.min(of.len().saturating_sub(1)) {
            self.recent.pop_front();
        }
        of.retain(|&i| !self.recent.contains(&self.entries[i].id));
        let seed = format!("{}{:?}", self.name, self.started);
        (!of.is_empty()).then(|| of[(super::beat::chance(&seed, n as i64) * of.len() as f64) as usize])
    }

    /// One step of a new routing (apply_routes). An output stays open when its route's sink is still this ME's;
    /// only its feed and FTB change then. DeckLink outputs open together (one playback group), so when this
    /// ME's set of DeckLink outputs changes, all of them reopen.
    fn reroute(&mut self, all: &[Route], phase: RoutePhase) -> Result<(), String> {
        let mine: Vec<&Route> = all.iter().filter(|r| r.me == self.name).collect();
        let decklinks = |rs: &mut dyn Iterator<Item = &Route>| -> Vec<String> {
            let mut v: Vec<String> = rs.filter_map(|r| if let Sink::DeckLink(d) = &r.sink { Some(d.clone()) } else { None }).collect();
            v.sort();
            v
        };
        // a failed output counts as one it has: a routing that changes something else (a trim, sent while dragging)
        // must not reopen the cards on air
        let dl_changed = decklinks(&mut mine.iter().copied()) != decklinks(&mut self.outputs.iter().map(|(r, _)| r).chain(self.down.iter().map(|(r, _)| r)));
        let stays = |r: &Route| mine.iter().any(|m| m.sink == r.sink) && !(dl_changed && matches!(r.sink, Sink::DeckLink(_)));
        match phase {
            RoutePhase::Retry => {
                self.reopen.now();
                Ok(())
            }
            RoutePhase::Close => {
                if dl_changed {
                    // a card being opened for the old routing: let go of it first
                    self.reopen.settle();
                }
                let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.outputs).into_iter().partition(|(r, _)| stays(r));
                for (r, mut o) in gone {
                    o.close(&self.gl);
                    drop(o);
                    self.say(format!("output closed: {}", super::route::describe(&r)));
                }
                self.outputs = keep;
                self.down.retain(|(r, _)| stays(r));
                Ok(())
            }
            RoutePhase::Open => {
                // the kept ones: their feed now
                for r in self.outputs.iter_mut().map(|(r, _)| r).chain(self.down.iter_mut().map(|(r, _)| r)) {
                    if let Some(m) = mine.iter().find(|m| m.sink == r.sink) {
                        *r = (*m).clone();
                    }
                }
                let new: Vec<Route> = mine.iter().filter(|m| m.sink != Sink::Window && !self.outputs.iter().any(|(r, _)| r.sink == m.sink) && !self.down.iter().any(|(r, _)| r.sink == m.sink)).map(|m| (*m).clone()).collect();
                // the DeckLink ones together, each other one alone: one that does not open keeps no other from opening
                let (cards, others): (Vec<Route>, Vec<Route>) = new.into_iter().partition(|r| matches!(r.sink, Sink::DeckLink(_)));
                let mut errors = vec![];
                for new in std::iter::once(cards).chain(others.into_iter().map(|r| vec![r])).filter(|n| !n.is_empty()) {
                    match (self.make_outputs)(&new) {
                        Ok(opened) => {
                            for (r, o) in new.into_iter().zip(opened) {
                                if let Err(e) = self.add_output(r.clone(), o) {
                                    errors.push(format!("{}: {}", super::route::describe(&r), e));
                                    self.down.push((r, e));
                                }
                            }
                        }
                        Err(e) => {
                            self.down.extend(new.into_iter().map(|r| (r, e.clone())));
                            errors.push(e);
                        }
                    }
                }
                let res = if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) };
                self.window_feed = mine.iter().find(|r| r.sink == Sink::Window).map(|r| feed_key(r)).unwrap_or(PROGRAM);
                self.follow_outputs();
                // feeds nobody takes any more
                let used = self.used_feeds();
                for k in self.feed_targets.keys().copied().filter(|k| !used.contains(k)).collect::<Vec<_>>() {
                    if let Some(t) = self.feed_targets.remove(&k) {
                        t.delete(&self.gl.gl);
                    }
                }
                if let Err(e) = &res {
                    self.say(format!("routing: {}", e));
                }
                res
            }
        }
    }

    /// An output that was opened goes on air (if it has the ME's frame size).
    fn add_output(&mut self, r: Route, mut o: Box<dyn Output>) -> Result<(), String> {
        if let Some((w, h)) = o.size().filter(|s| *s != (self.width, self.height)) {
            o.close(&self.gl);
            return Err(format!("{}x{}, but ME {} is {}x{}", w, h, self.name, self.width, self.height));
        }
        self.say(format!("output: {} ← {} {}{}", super::route::describe(&r), self.name, r.feed.name(), if r.ftb { "" } else { " (no FTB)" }));
        self.outputs.push((r, o));
        Ok(())
    }

    /// The ME's frame rate and pace from the outputs it has now (a failed card: its frame rate stays).
    fn follow_outputs(&mut self) {
        self.clocked = self.outputs.iter().any(|(_, o)| o.frame_rate().is_some());
        let kept = self.down.iter().any(|(r, _)| is_card(r)).then_some(self.fps_cfg);
        self.fps_cfg = self.outputs.iter().find_map(|(_, o)| o.frame_rate()).or(kept).unwrap_or(self.fps_default);
    }

    /// Tries the failed outputs again every few seconds. DeckLink cards open on a thread. An ME's cards start
    /// together (fill and key on the same frame), so when one comes back the others restart with it; they stay on
    /// air until it is known that the failed one opens.
    fn retry_step(&mut self) {
        if let Some(a) = self.reopen.finished() {
            match a.opened {
                Ok(mut cards) if a.probe => {
                    let (others, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.outputs).into_iter().partition(|(r, _)| is_card(r));
                    self.outputs = keep;
                    for (r, mut o) in others {
                        o.close(&self.gl);
                        cards.0.push(o);
                        self.say(format!("{} restarts together with the output that comes back", super::route::describe(&r)));
                        self.down.push((r, "restarts together with the ME's other DeckLink outputs".into()));
                    }
                    self.follow_outputs();
                    let all = self.down.iter().map(|(r, _)| r).filter(|r| is_card(r)).cloned().collect();
                    self.reopen.start(self.make_outputs, all, false, cards);
                }
                Ok(cards) => self.back(a.routes, cards.0),
                Err(e) => self.still_down(&a.routes, e),
            }
        }
        if self.down.is_empty() {
            return self.reopen.idle();
        }
        if !self.reopen.due() {
            return;
        }
        let (cards, others): (Vec<Route>, Vec<Route>) = self.down.iter().map(|(r, _)| r.clone()).partition(is_card);
        for r in others {
            let r = vec![r];
            match (self.make_outputs)(&r) {
                Ok(o) => self.back(r, o),
                Err(e) => self.still_down(&r, e),
            }
        }
        self.reopen.again();
        if !cards.is_empty() {
            let probe = self.outputs.iter().any(|(r, _)| is_card(r));
            self.reopen.start(self.make_outputs, cards, probe, Cards(vec![]));
        }
    }

    /// Failed outputs that were opened again.
    fn back(&mut self, routes: Vec<Route>, opened: Vec<Box<dyn Output>>) {
        for (r, o) in routes.into_iter().zip(opened) {
            // the route as it is now (its feed or trim may have changed meanwhile)
            let Some(i) = self.down.iter().position(|(d, _)| d.sink == r.sink) else { continue };
            let (r, _) = self.down.remove(i);
            match self.add_output(r.clone(), o) {
                Ok(()) => self.reopen.opened(),
                Err(e) => self.down.push((r, e)),
            }
        }
        self.follow_outputs();
        self.reopen.again();
    }

    fn still_down(&mut self, routes: &[Route], e: String) {
        for (r, why) in self.down.iter_mut().filter(|(d, _)| routes.iter().any(|r| r.sink == d.sink)) {
            if *why != e {
                say(&self.log, format!("{}still down: {}: {}", self.tag, super::route::describe(r), e));
                *why = e.clone();
            }
        }
        self.reopen.again();
    }

    /// the feeds the outputs and the window take
    fn used_feeds(&self) -> Vec<FeedKey> {
        let mut v: Vec<FeedKey> = self.outputs.iter().map(|(r, _)| feed_key(r)).collect();
        if self.window.is_some() {
            v.push(self.window_feed);
        }
        v
    }

    /// Renders a feed into `fbo`: `mix` = the PGM/PVW layers, `keys` = per key (texture, level), both before FTB;
    /// `keep` = 1 - FTB for feeds that follow it.
    fn compose(&self, fbo: GLuint, feed: Feed, keep: f32, mix: &[(GLuint, f32)], keys: &[Option<(GLuint, f32)>]) {
        let g = &self.gl.gl;
        let (w, h) = (self.width, self.height);
        let base: Vec<(GLuint, f32)> = match feed {
            Feed::Program | Feed::Clean => mix.iter().map(|&(t, a)| (t, a * keep)).collect(),
            Feed::Key(_) | Feed::Keys => vec![],
        };
        self.mixer.weighted_sum(g, fbo, w, h, &base);
        let over: Vec<(GLuint, f32)> = keys
            .iter()
            .enumerate()
            .filter(|(k, _)| match feed {
                Feed::Program | Feed::Keys => true,
                Feed::Key(i) => *k == i,
                Feed::Clean => false,
            })
            .filter_map(|(_, x)| x.map(|(t, a)| (t, a * keep)))
            .collect();
        self.mixer.over(g, fbo, w, h, &over);
    }

    /// One frame, in the stages the timing shows: commands (transitions), sources, compose, outputs, window,
    /// multiview.
    fn frame(&mut self, dt: f64) -> Result<(), String> {
        let mix = self.advance(dt);
        self.lap.mark(&mut self.times, Stage::Commands);
        let tex = self.sources(dt)?;
        self.lap.mark(&mut self.times, Stage::Sources);
        self.poll_gpu();
        self.gpu_begin(0);
        self.compose_feeds(mix, &tex);
        self.lap.mark(&mut self.times, Stage::Compose);
        self.gpu_end(0);
        self.gpu_begin(1);
        self.present_outputs();
        self.lap.mark(&mut self.times, Stage::Outputs);
        self.gpu_end(1);
        self.present_window();
        self.lap.mark(&mut self.times, Stage::Window);
        self.gpu_begin(2);
        self.multiview(&tex);
        self.gpu_end(2);
        self.lap.mark(&mut self.times, Stage::Multiview);
        Ok(())
    }

    /// The transitions one frame on: AUTO (its mix, the swap at the end), the keys' fades, FTB.
    fn advance(&mut self, dt: f64) -> f64 {
        let mut mix = 0.0;
        if let Some(t) = self.auto {
            mix = t.elapsed().as_secs_f64() / self.rate.max(1e-6);
            if mix >= 1.0 {
                self.swap();
                mix = 0.0;
            }
        }
        for d in self.keys.iter_mut() {
            d.step();
        }
        self.start_keys();
        let ftb_step = if self.rate <= 0.0 { 1.0 } else { dt / self.rate };
        self.ftb = if self.ftb_on { (self.ftb + ftb_step).min(1.0) } else { (self.ftb - ftb_step).max(0.0) };
        mix
    }

    /// Finished loads to their place, the sources told to render their next frame (on their threads), the feeds'
    /// framebuffers made, and the sources' newest frames taken.
    fn sources(&mut self, dt: f64) -> Result<Textures, String> {
        self.land();
        self.arm();
        self.rescale();
        self.frame += 1;
        // the program first: when the ME falls behind, the preview renders only every 4th frame (not during
        // AUTO: then it is going on air)
        let period = 1.0 / self.fps_cfg.max(1.0);
        let pvw_due = self.auto.is_some() || dt <= 1.25 * period || self.frame % 4 == 0;
        // on air every frame (or as capped); behind: off-air keys like the preview
        let tick = |s: &Arc<SceneThread>| s.tick(self.tick, self.pool.cap(&s.name));
        if let Some(s) = &self.pgm {
            tick(s);
        }
        if let (Some(s), true) = (&self.pvw, pvw_due) {
            tick(s);
        }
        for d in &self.keys {
            if let (Some(s), true) = (&d.src, d.level > 0.0 || d.on || pvw_due) {
                tick(s);
            }
        }
        self.count_missed();
        // the feeds' framebuffers, made when first taken
        for k in self.used_feeds() {
            if k != PROGRAM && !self.feed_targets.contains_key(&k) {
                let t = RenderTarget::new(&self.gl.gl, self.width, self.height)?;
                self.feed_targets.insert(k, t);
            }
        }
        let (g, r) = (&self.gl.gl, self.reader);
        Ok(Textures {
            pgm: self.pgm.as_ref().and_then(|s| s.acquire(g, r)),
            pvw: self.pvw.as_ref().and_then(|s| s.acquire(g, r)),
            keys: self.keys.iter().map(|d| d.src.as_ref().and_then(|s| s.acquire(g, r))).collect(),
        })
    }

    /// The GPU times of an earlier frame, when the timer has them.
    fn poll_gpu(&mut self) {
        if let Some(t) = self.gpu.as_mut() {
            let mut out = [None; GPU_STAGES.len()];
            t.poll(&self.gl.gl, &mut out);
            for (s, ms) in GPU_STAGES.iter().zip(out) {
                if let Some(ms) = ms {
                    self.stats.add_gpu(*s, ms);
                }
            }
        }
    }

    fn gpu_begin(&mut self, stage: usize) {
        if let Some(t) = self.gpu.as_mut() {
            t.begin(stage);
        }
    }

    fn gpu_end(&mut self, stage: usize) {
        if let Some(t) = self.gpu.as_mut() {
            t.end(stage);
        }
    }

    /// Every feed: program = PGM * (1 - mix) + PVW * mix, the keys over it, then FTB (where the feed has it), then
    /// the ME's brightness times the output's trim. The program goes into the context's framebuffer (the multiview
    /// shows it as it was before the brightness), the other feeds beside it.
    fn compose_feeds(&mut self, mix: f64, tex: &Textures) {
        let keep = (1.0 - self.ftb) as f32;
        let mut layers = vec![];
        if let Some(t) = tex.pgm {
            layers.push((t, (1.0 - mix) as f32));
        }
        if let (Some(t), true) = (tex.pvw, self.auto.is_some()) {
            layers.push((t, mix as f32));
        }
        let keys: Vec<Option<(GLuint, f32)>> = self.keys.iter().zip(&tex.keys).map(|(d, t)| Some(((*t)?, d.level as f32))).collect();
        self.compose(self.gl.fbo, Feed::Program, keep, &layers, &keys);
        self.multiview_program();
        self.dim(self.gl.fbo, self.brightness);
        for (&(feed, ftb, trim), t) in &self.feed_targets {
            self.compose(t.fbo, feed, if ftb { keep } else { 1.0 }, &layers, &keys);
            self.dim(t.fbo, self.brightness * trim as f64 / TRIM_STEPS as f64);
        }
    }

    /// Darkens a feed's framebuffer (colour only), unless the factor is 1.
    fn dim(&self, fbo: GLuint, factor: f64) {
        if factor < 0.999 {
            self.mixer.dim(&self.gl.gl, fbo, self.width, self.height, factor.max(0.0) as f32);
        }
    }

    /// The framebuffer that holds a feed.
    fn feed_fbo(&self, k: FeedKey) -> GLuint {
        if k == PROGRAM {
            self.gl.fbo
        } else {
            self.feed_targets.get(&k).map(|t| t.fbo).unwrap_or(self.gl.fbo)
        }
    }

    /// Each output its feed. One that fails is closed (on a thread of its own: a card may take seconds) and listed as
    /// down; the others and the ME go on, at the same frame rate, paced by the system clock when the card that failed
    /// was the one that clocked them.
    fn present_outputs(&mut self) {
        self.identify.draw(&self.gl.gl, (self.width, self.height), self.tick.time, self.fps_cfg, self.gl.fbo);
        let fbos: Vec<GLuint> = self.outputs.iter().map(|(r, _)| self.identify.of(&r.sink).unwrap_or_else(|| self.feed_fbo(feed_key(r)))).collect();
        let mut failed = vec![];
        for (i, ((_, o), fbo)) in self.outputs.iter_mut().zip(fbos).enumerate() {
            if let Err(e) = o.present(&self.gl, fbo, self.frame) {
                failed.push((i, e));
            }
        }
        for (i, e) in failed.into_iter().rev() {
            let (r, mut o) = self.outputs.remove(i);
            o.close(&self.gl);
            o.retire();
            self.say(format!("OUTPUT DOWN: {}: {} (the ME goes on)", super::route::describe(&r), e));
            self.down.push((r, e));
            self.reopen.failed();
            self.clocked = self.outputs.iter().any(|(_, o)| o.frame_rate().is_some());
        }
    }

    /// The output window (HDMI): with vsync (unless DeckLink clocks the ME) the swap paces the ME.
    /// A window that fails is tried again every second.
    fn present_window(&mut self) {
        let fbo = self.identify.of(&Sink::Window).unwrap_or_else(|| self.feed_fbo(self.window_feed));
        let Some(win) = self.window.clone() else { return };
        let (ww, wh) = win.size();
        if ww == 0 || wh == 0 || self.window_down.as_ref().is_some_and(|(_, again)| Instant::now() < *again) {
            return;
        }
        let t = Instant::now();
        // the display's refresh is waited for here; the swap (which would hold ANGLE's lock while it waits, and so every
        // patch) then finds a free buffer
        self.linked = self.vsync && !self.clocked && self.wait_refresh(&win);
        if self.linked && self.swap_delay.s > 0.0 {
            gl::without_turn(|| std::thread::sleep(Duration::from_secs_f64(self.swap_delay.s)));
        }
        let swap = Instant::now();
        let interval = if !self.vsync || self.clocked { 0 } else if self.linked { 1 } else { win.interval(self.fps_cfg) };
        let res = self.gl.present_from(&win.surface, ww, wh, fbo, self.width, self.height, Some(interval));
        self.swap_ms = t.elapsed().as_secs_f64() * 1000.0;
        if self.linked {
            let waited = swap.elapsed().as_secs_f64();
            self.swap_worst = self.swap_worst.max(waited * 1000.0);
            self.swap_delay.swapped(waited, 1.0 / Some(win.hz()).filter(|hz| *hz > 0.0).unwrap_or(60.0));
        }
        match res {
            Ok(()) => {
                if self.window_down.take().is_some() {
                    self.say("output window: back");
                }
            }
            Err(e) => {
                // the rest of the frame needs the context, not the window; no swap paces the next one
                self.gl.make_current_surfaceless();
                self.swap_ms = 0.0;
                if self.window_down.is_none() {
                    self.say(format!("OUTPUT DOWN: window: {} (the ME goes on)", e));
                }
                self.window_down = Some((e, Instant::now() + Duration::from_secs(1)));
            }
        }
    }

    /// Waits for the refresh the next frame is for; false: not possible here (the swap has to wait).
    #[cfg(target_os = "macos")]
    fn wait_refresh(&mut self, win: &OutSurface) -> bool {
        let id = win.display.load(Ordering::Relaxed);
        if id == 0 || self.link_again.is_some_and(|t| Instant::now() < t) {
            return false;
        }
        if self.link.as_ref().is_none_or(|l| l.id != id) {
            self.link = None;
            self.link = crate::display::Link::new(id);
        }
        let n = win.interval(self.fps_cfg) as u64;
        let more = self.link.as_mut().and_then(|l| gl::without_turn(|| l.wait(n)));
        self.link_again = None;
        if let Some(more) = more {
            self.refreshes_missed = more.div_ceil(n.max(1)) as u32;
        } else {
            self.link = None;
            self.link_again = Some(Instant::now() + Duration::from_secs(2));
        }
        more.is_some()
    }
    #[cfg(not(target_os = "macos"))]
    fn wait_refresh(&mut self, _: &OutSurface) -> bool {
        false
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
            let after: Vec<(GLuint, f32)> = self.keys.iter().zip(&tex.keys).filter(|(d, _)| d.on != d.tie).filter_map(|(_, t)| Some(((*t)?, 1.0))).collect();
            self.mixer.over(g, self.pvw_full.fbo, w, h, &after);
            self.shrink(self.pvw_full.fbo, self.slots[self.slot].1.fbo);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo) };
        // fences, no glFinish: the UI's GPU waits for this frame, the sources' GPUs for these reads
        for src in [&self.pgm, &self.pvw].into_iter().flatten().chain(self.keys.iter().filter_map(|d| d.src.as_ref())) {
            src.release(g, self.reader);
        }
        self.frames.slots.publish(g, self.slot, tex.pvw.is_some());
    }
}

/// A DeckLink output: an ME's cards open and start together.
fn is_card(r: &Route) -> bool {
    matches!(r.sink, Sink::DeckLink(_))
}

/// `src` is the patch `name`, and running: a crashed or stuck one is loaded again when it is asked for.
fn runs(src: &Option<Arc<SceneThread>>, name: &str) -> bool {
    src.as_ref().is_some_and(|s| s.name == name && s.healthy())
}

/// Frames in a row an ME may crash in before it stops.
const MAX_CRASHES: u32 = 100;

/// How long the page shows a crash of the ME's own code.
const CRASH_SHOWN: Duration = Duration::from_secs(60);

/// A feed as outputs take it: what (feed), whether it fades with FTB, its trim in TRIM_STEPS (outputs with the
/// same key share one framebuffer).
type FeedKey = (Feed, bool, u16);

/// trim steps: 1/1000
const TRIM_STEPS: u16 = 1000;

fn feed_key(r: &Route) -> FeedKey {
    (r.feed, r.ftb, (r.trim.clamp(0.0, 1.0) * TRIM_STEPS as f64).round() as u16)
}

/// The program feed with FTB, untrimmed: it lives in the context's framebuffer.
const PROGRAM: FeedKey = (Feed::Program, true, TRIM_STEPS);

/// The sources' frames taken for this frame (released at its end).
struct Textures {
    pgm: Option<GLuint>,
    pvw: Option<GLuint>,
    keys: Vec<Option<GLuint>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::png_sequence::PngSequence;

    fn png_outputs(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, String> {
        routes
            .iter()
            .map(|r| match &r.sink {
                Sink::Png(d, f) => {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                    Ok(Box::new(PngSequence { dir: d.clone(), frames: f.clone() }) as Box<dyn Output>)
                }
                Sink::Syphon(n) if n == "missing" => Err("no such output".into()),
                Sink::Syphon(n) => Ok(Box::new(Failing(n == "panics")) as Box<dyn Output>),
                _ => Err("test: png only".into()),
            })
            .collect()
    }

    /// Frames 5 to 8 fail: with an error, or with a panic.
    struct Failing(bool);
    impl Output for Failing {
        fn present(&mut self, _: &Context, _: GLuint, index: u64) -> Result<(), String> {
            match (5..=8).contains(&index) {
                true if self.0 => panic!("test output"),
                true => Err("cable out".into()),
                false => Ok(()),
            }
        }
        fn frame_rate(&self) -> Option<f64> {
            Some(40.0)
        }
    }

    /// An output that fails is closed and reported; the ME goes on with the others at the failed one's frame rate, and
    /// a routing that only changes a trim does not touch it. A crash in the ME's own frame costs that frame.
    #[test]
    fn swaps_later_when_the_queue_is_full() {
        let mut d = SwapDelay::default();
        d.swapped(0.030, 0.02);
        d.swapped(0.0002, 0.02);
        assert_eq!(d.s, 0.0, "a single slow swap changes nothing");
        // a buffer comes free 7 ms after the refresh
        let mut waits = 0;
        for _ in 0..200 {
            let w = (0.007 - d.s).max(0.0) + 0.0002;
            waits += (w > 0.001) as u32;
            d.swapped(w, 0.02);
        }
        assert!(waits <= 10, "{} of 200 swaps waited", waits);
        for _ in 0..10 {
            d.swapped(0.02, 0.02);
        }
        assert!(d.s <= 0.012 + 1e-9, "never the whole period");
        for _ in 0..1500 {
            d.swapped(0.0002, 0.02);
        }
        assert_eq!(d.s, 0.0);
    }

    #[test]
    fn an_me_survives_failing_outputs() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let out = std::env::temp_dir().join(format!("cn-failing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let frames: Vec<u64> = (1..100_000).collect();
        let route = |sink| Route { sink, me: "A".into(), feed: Feed::Program, ftb: true, trim: 1.0, on: true };
        let gl = Context::new(16, 16).unwrap();
        for name in ["fails", "panics"] {
            let dir = out.join(name);
            let routes = vec![route(Sink::Syphon(name.into())), route(Sink::Png(dir.to_string_lossy().into_owned(), frames.clone()))];
            let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
            let settings = MeSettings { rate: 1.0, automix: false, fps: 10.0, vsync: false, pool: test_pool(), clock: Default::default(), master: true, reader: 0 };
            let spec = MeSpec { name: "A".into(), folder: None, config, routes: routes.clone(), window: None };
            let a = start(spec, gl.share_group(), settings, png_outputs, Default::default(), true).unwrap();
            std::thread::sleep(Duration::from_millis(1000));
            let v = a.view.lock().unwrap().clone();
            assert_eq!(v.error, None, "{}: it goes on", name);
            assert_eq!(v.target_fps, 40.0, "{}: at the same frame rate", name);
            assert_eq!(v.warnings.len(), 1, "{}: {:?}", name, v.warnings);
            assert!(dir.join("frame_0009.png").exists(), "{}: the other output goes on", name);
            if name == "panics" {
                assert!(v.down.is_empty());
                assert!(v.warnings[0].contains("test output"), "{:?}", v.warnings);
                continue;
            }
            assert_eq!(v.down, [(routes[0].clone(), "cable out".to_string())]);
            assert!(dir.join("frame_0005.png").exists(), "the others get the frame that failed");
            let mes = vec![("A".to_string(), a.sender())];
            let trimmed = vec![Route { trim: 0.5, ..routes[0].clone() }, routes[1].clone()];
            apply_routes(&mes, &trimmed).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(a.view.lock().unwrap().down[0].0, trimmed[0], "still down, with its new trim");
            // opened again: it works (its bad frames are over); the other output is not touched
            retry_outputs(&mes).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            assert!(a.view.lock().unwrap().warnings.is_empty(), "back");
            // one that does not open is down too, and keeps no other from opening
            let more = dir.join("more");
            let unopened = vec![routes[0].clone(), route(Sink::Syphon("missing".into())), route(Sink::Png(more.to_string_lossy().into_owned(), frames.clone()))];
            assert!(apply_routes(&mes, &unopened).unwrap_err().contains("no such output"));
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(a.view.lock().unwrap().down, [(unopened[1].clone(), "no such output".to_string())]);
            assert!(count(&more) > 0);
            apply_routes(&mes, &routes[1..]).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            assert!(a.view.lock().unwrap().warnings.is_empty(), "no longer routed: no longer missed");
        }
        let _ = std::fs::remove_dir_all(&out);
    }

    /// Test cards, by device: "gone" does not open while GONE, "bad" fails once (its third frame after BREAK).
    static GONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static BREAK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static OPENED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());
    struct Card(bool);
    impl Output for Card {
        fn present(&mut self, _: &Context, _: GLuint, _: u64) -> Result<(), String> {
            if self.0 && BREAK.swap(false, Ordering::SeqCst) { Err("the card stopped taking frames".into()) } else { Ok(()) }
        }
        fn frame_rate(&self) -> Option<f64> {
            Some(40.0)
        }
    }
    fn cards(routes: &[Route]) -> Result<Vec<Box<dyn Output>>, String> {
        let names: Vec<String> = routes.iter().filter_map(|r| r.decklink_device().map(String::from)).collect();
        OPENED.lock().unwrap().push(names.clone());
        std::thread::sleep(Duration::from_millis(300)); // a card is slow to open
        if names.iter().any(|n| n == "bad") && GONE.load(Ordering::SeqCst) {
            return Err("bad: no such device".into());
        }
        Ok(names.iter().map(|n| Box::new(Card(n == "bad")) as Box<dyn Output>).collect())
    }

    /// Fill + key on two cards; the key fails and its card is gone for a while: the fill stays on air and the ME keeps
    /// its pace while the key is tried again; once it opens, both restart together. A routing that changes in the
    /// middle of a try is not disturbed by it.
    #[test]
    fn failed_cards_come_back_by_themselves() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let route = |sink: &str, feed| Route { sink: Sink::DeckLink(sink.into()), me: "A".into(), feed, ftb: true, trim: 1.0, on: true };
        let routes = vec![route("good:1080p50:fill", Feed::Keys), route("bad:1080p50:key", Feed::Keys)];
        let gl = Context::new(16, 16).unwrap();
        let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
        let log: Log = Default::default();
        let settings = MeSettings { rate: 1.0, automix: false, fps: 10.0, vsync: false, pool: test_pool(), clock: Default::default(), master: true, reader: 0 };
        let spec = MeSpec { name: "A".into(), folder: None, config, routes: routes.clone(), window: None };
        let a = start(spec, gl.share_group(), settings, cards, log.clone(), true).unwrap();
        let mes = vec![("A".to_string(), a.sender())];
        let opened = || std::mem::take(&mut *OPENED.lock().unwrap());
        let view = || a.view.lock().unwrap().clone();
        let wait = |what: &str, ok: &dyn Fn() -> bool| {
            let t = Instant::now();
            while !ok() {
                assert!(t.elapsed() < Duration::from_secs(8), "{}: {:?} {:?}", what, view().down, log.lock().unwrap());
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        assert_eq!(opened(), [["good", "bad"]]);
        GONE.store(true, Ordering::SeqCst);
        BREAK.store(true, Ordering::SeqCst);
        wait("the key fails", &|| view().down.len() == 1);
        assert!((1..=3).contains(&view().retry_in), "the page shows when it is tried again");
        // by itself after 3 s: only the failed one, the fill stays on air
        wait("tried", &|| view().down[0].1 == "bad: no such device");
        assert_eq!(opened(), [["bad"]]);
        assert_eq!((view().down.len(), view().target_fps), (1, 40.0));
        // its card is back; the operator does not want to wait
        GONE.store(false, Ordering::SeqCst);
        retry_outputs(&mes).unwrap();
        wait("back", &|| view().down.is_empty() && OPENED.lock().unwrap().len() == 2);
        let o = opened();
        assert_eq!(o[0], ["bad"]);
        let mut both = o[1].clone();
        both.sort();
        assert_eq!(both, ["bad", "good"], "both restart together");
        // down again, and the routing drops it while it is being opened
        BREAK.store(true, Ordering::SeqCst);
        wait("fails again", &|| view().down.len() == 1);
        retry_outputs(&mes).unwrap();
        wait("trying", &|| !OPENED.lock().unwrap().is_empty());
        apply_routes(&mes, &routes[..1]).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(view().down.is_empty() && view().error.is_none());
        assert_eq!(opened(), [vec!["bad"], vec!["good"]]);
        drop(a);
    }

    /// The bauchbinde patches as one group, in a show root of their own (no layout.json: the show's own one,
    /// made on the web page, does not change the tests).
    fn test_pool() -> Arc<Pool> {
        let root = std::env::temp_dir().join(format!("cn-pool-root-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let video = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shows/bauchbinde/video");
        let groups = vec![super::super::pool::Group { name: "video".into(), folder: video, restart: None }];
        Arc::new(Pool::new(root, groups, false, &[]).unwrap())
    }

    fn count(dir: &std::path::Path) -> usize {
        std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
    }

    /// A key whose patch has an out animation (`outSeconds`): going off sets `onAir` to 0 and keeps the key up
    /// for that long; without one it fades.
    #[test]
    fn key_plays_its_out_animation() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = test_pool();
        let e = pool.entries().iter().find(|e| e.name.contains("-lt-")).cloned().unwrap();
        let gl = Context::new(16, 16).unwrap();
        let src = pool.source(&e, (32, 18), true, false, gl.share_group(), Default::default(), String::new()).unwrap();
        let mut d = KeyLayer { src: Some(src.clone()), on: true, level: 1.0, ..Default::default() };
        let until = Instant::now() + Duration::from_secs(5);
        while src.status() != super::super::scene_thread::Status::Ready && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(src.out_seconds(), None, "no out animation: a fade");
        d.auto(0.5);
        assert!(!d.on && d.fade.is_some() && d.out.is_none());
        // the patch says its out animation takes 0.2 s (here set from outside, as the patch would)
        d = KeyLayer { src: Some(src.clone()), on: true, level: 1.0, ..Default::default() };
        src.set_var("outSeconds", 0.2);
        let mut t = 0;
        while src.out_seconds().is_none() && t < 200 {
            src.tick(Tick::frame(t + 1, 50.0), Default::default());
            std::thread::sleep(Duration::from_millis(20));
            t += 1;
        }
        assert_eq!(src.out_seconds(), Some(0.2));
        d.auto(0.5);
        assert!(!d.on && d.fade.is_none() && d.out.is_some());
        d.step();
        assert_eq!(d.level, 1.0, "up while the patch animates out");
        std::thread::sleep(Duration::from_millis(250));
        d.step();
        assert_eq!(d.level, 0.0);
        assert!(d.src.is_none(), "off air and disarmed: unloaded");
        // armed again before it went off: it stays
        d = KeyLayer { src: Some(src.clone()), on: false, level: 0.0, tie: true, aired: true, ..Default::default() };
        d.step();
        assert!(d.src.is_some(), "armed: kept");
        // only picked as the source (never on air): kept for the next CUT / AUTO
        d = KeyLayer { src: Some(src.clone()), ..Default::default() };
        d.step();
        assert!(d.src.is_some(), "not on air yet: kept");
    }

    /// A running ME takes a new routing: an output moves to another ME (closed there first), one is added. Two MEs
    /// on one show clock (A drives it, B follows) and one pool.
    #[test]
    fn reroute_moves_outputs_between_mes() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = test_pool();
        let clock = Arc::new(Clock::default());
        let out = std::env::temp_dir().join(format!("cn-reroute-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let frames: Vec<u64> = (1..100_000).collect();
        let png = |name: &str, me: &str, feed| Route { sink: Sink::Png(out.join(name).to_string_lossy().into_owned(), frames.clone()), me: me.into(), feed, ftb: true, trim: 1.0, on: true };
        let gl = Context::new(16, 16).unwrap();
        let log: Log = Default::default();
        let config = MeConfig { width: Some(32), height: Some(18), ..Default::default() };
        let settings = |reader: usize| MeSettings { rate: 1.0, automix: false, fps: 30.0, vsync: false, pool: pool.clone(), clock: clock.clone(), master: reader == 0, reader };
        let spec = |name: &str, routes| MeSpec { name: name.into(), folder: None, config: config.clone(), routes, window: None };
        let a = start(spec("A", vec![png("one", "A", Feed::Program)]), gl.share_group(), settings(0), png_outputs, log.clone(), true).unwrap();
        let b = start(spec("B", vec![]), gl.share_group(), settings(1), png_outputs, log.clone(), true).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert!(count(&out.join("one")) > 0, "A writes one");
        let mes = vec![("A".to_string(), a.sender()), ("B".to_string(), b.sender())];
        // an ME that does not exist: refused, nothing changes
        assert!(apply_routes(&mes, &[png("one", "C", Feed::Program)]).is_err());
        apply_routes(&mes, &[png("one", "B", Feed::Clean), png("two", "A", Feed::Keys)]).unwrap();
        let log_text = log.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
        assert!(log_text.contains("A: output closed: PNG"), "{}", log_text);
        assert!(log_text.contains("B: output: PNG") && log_text.contains("B clean"), "{}", log_text);
        let n = count(&out.join("one"));
        std::thread::sleep(Duration::from_millis(400));
        assert!(count(&out.join("two")) > 0, "A writes two");
        assert!(count(&out.join("one")) > n, "B goes on writing one");
        // the test image on one output (its feed is empty), while it is asked for
        let last = |name: &str| {
            let mut files: Vec<_> = std::fs::read_dir(out.join(name)).unwrap().flatten().map(|f| f.path()).collect();
            files.sort();
            // (the last one may still be written)
            std::fs::read(&files[files.len() - 2]).unwrap()
        };
        let empty = last("two");
        let ask = super::super::identify::Ask { route: png("two", "A", Feed::Keys), lines: ["PNG".into(), "two".into()], flash: false };
        for (_, tx) in &mes {
            tx.send(Cmd::Identify(vec![ask.clone()])).unwrap();
        }
        std::thread::sleep(Duration::from_millis(500));
        // (the frame at its edge: white, opaque)
        let white = |png: &[u8]| png.windows(64).any(|w| w.iter().all(|b| *b == 255));
        assert!(white(&last("two")) && !white(&empty), "the test image");
        assert!(!white(&last("one")), "the other output shows its feed");
        std::thread::sleep(Duration::from_millis(2200));
        assert!(last("two") == empty, "nobody asks any more: its feed again");
        drop((a, b));
        let _ = std::fs::remove_dir_all(&out);
    }

    /// A show started again has its last program and preview, also the same patch on both.
    #[test]
    fn starts_as_it_was() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = test_pool();
        let ids: Vec<String> = pool.entries().iter().map(|e| e.id.clone()).collect();
        let gl = Context::new(16, 16).unwrap();
        for (pgm, pvw) in [(0, 1), (1, 1)] {
            let want = (Some(ids[pgm].clone()), Some(ids[pvw].clone()));
            pool.set_last_on("A", want.clone());
            let settings = MeSettings { rate: 1.0, automix: false, fps: 30.0, vsync: false, pool: pool.clone(), clock: Default::default(), master: true, reader: 0 };
            let spec = MeSpec { name: "A".into(), folder: None, config: MeConfig { width: Some(32), height: Some(18), ..Default::default() }, routes: vec![], window: None };
            let a = start(spec, gl.share_group(), settings, png_outputs, Default::default(), false).unwrap();
            let until = Instant::now() + Duration::from_secs(20);
            while a.view.lock().unwrap().on() != Some(want.clone()) {
                assert!(Instant::now() < until, "{:?} is not {:?}", a.view.lock().unwrap().on(), want);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// Outputs with the same feed, FTB and trim share a framebuffer; the program with FTB, untrimmed, is the
    /// context's own.
    #[test]
    fn feed_keys_by_trim() {
        let r = |trim: f64| Route { sink: Sink::Window, me: "A".into(), feed: Feed::Program, ftb: true, trim, on: true };
        assert_eq!(feed_key(&r(1.0)), PROGRAM);
        assert_eq!(feed_key(&r(0.5)), (Feed::Program, true, 500));
        assert_eq!(feed_key(&r(0.5004)), feed_key(&r(0.5)), "steps of 1/1000");
        assert_eq!(feed_key(&r(2.0)), PROGRAM, "clamped");
    }

    /// Two MEs take the same key: one source renders it for both. It restarts on take (an lt- patch), so each ME
    /// also has a fresh copy waiting at its first frame, which goes on air with the key.
    #[test]
    fn mes_share_a_source() {
        let _gl = gl::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = test_pool();
        let key = pool.entries().iter().position(|e| e.name.contains("-lt-")).unwrap();
        let id = pool.entries()[key].id.clone();
        assert!(pool.restart(&pool.entries()[key]));
        let clock = Arc::new(Clock::default());
        let gl = Context::new(16, 16).unwrap();
        let log: Log = Default::default();
        let config = MeConfig { width: Some(32), height: Some(18), keys: Some(3), ..Default::default() };
        let settings = |reader: usize| MeSettings { rate: 0.1, automix: false, fps: 30.0, vsync: false, pool: pool.clone(), clock: clock.clone(), master: reader == 0, reader };
        let spec = |name: &str| MeSpec { name: name.into(), folder: None, config: config.clone(), routes: vec![], window: None };
        let a = start(spec("A"), gl.share_group(), settings(0), png_outputs, log.clone(), true).unwrap();
        let b = start(spec("B"), gl.share_group(), settings(1), png_outputs, log.clone(), true).unwrap();
        for h in [&a, &b] {
            h.send(Cmd::Act(Action::KeySource(2, key)));
        }
        std::thread::sleep(Duration::from_millis(600));
        let view = |h: &MeHandle| h.view.lock().unwrap().keys.clone();
        assert_eq!(view(&a).len(), 3, "three key layers");
        assert_eq!(view(&a)[2].src.as_deref(), Some(id.as_str()));
        assert_eq!(view(&b)[2].src.as_deref(), Some(id.as_str()));
        assert_eq!(pool.live_sources(&id), 1, "one source for both MEs (the fresh copies are their own)");
        for h in [&a, &b] {
            h.send(Cmd::Act(Action::KeyCut(2)));
        }
        std::thread::sleep(Duration::from_millis(400));
        assert!(view(&a)[2].on && view(&b)[2].on);
        assert!(!view(&a)[2].tie);
        // armed from the grid: the source again (tapped: armed), tapped once more: disarmed
        a.send(Cmd::Act(Action::KeyArm(1, key)));
        std::thread::sleep(Duration::from_millis(100));
        assert!(view(&a)[1].tie);
        a.send(Cmd::Act(Action::KeyArm(1, key)));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!view(&a)[1].tie);
        // restart on take on preview: cued, it runs there; its fresh copy loads meanwhile and goes on air at the CUT
        a.send(Cmd::Act(Action::CueIndex(key)));
        std::thread::sleep(Duration::from_millis(1200));
        a.send(Cmd::Act(Action::Cut));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(a.view.lock().unwrap().pgm.as_ref().map(|p| p.0.clone()).as_deref(), Some(id.as_str()));
        let log_text = log.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
        assert!(!log_text.contains("not loaded yet"), "{}", log_text);
        let t0 = clock.now();
        std::thread::sleep(Duration::from_millis(300));
        assert!(clock.now() > t0, "A drives the show clock");
        // a PGM button changes only the program: the patch on preview goes on air and stays on preview
        let scene = pool.entries().iter().position(|e| !e.name.contains("-lt-")).unwrap();
        let scene_id = pool.entries()[scene].id.clone();
        let rows = |h: &MeHandle| {
            let v = h.view.lock().unwrap();
            (v.pgm.as_ref().map(|p| p.0.clone()), v.pvw.as_ref().map(|p| p.0.clone()))
        };
        a.send(Cmd::Act(Action::CueIndex(scene)));
        std::thread::sleep(Duration::from_millis(800));
        a.send(Cmd::Act(Action::Program(scene)));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(rows(&a), (Some(scene_id.clone()), Some(scene_id.clone())));
        a.send(Cmd::Act(Action::Program(key)));
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(rows(&a), (Some(id.clone()), Some(scene_id.clone())), "preview untouched");
        // the page names the patch by id: a stale index does not matter
        let third = pool.entries().iter().find(|e| e.id != id && e.id != scene_id).unwrap().id.clone();
        a.send(Cmd::ActOn(third.clone(), Action::CueIndex(usize::MAX)));
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(rows(&a).1, Some(third.clone()));
        a.send(Cmd::ActOn("no/such".into(), Action::CueIndex(scene)));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(rows(&a).1, Some(third.clone()), "an unknown id does nothing");
        assert!(log.lock().unwrap().iter().any(|l| l.contains("no/such: no such patch")));
        // the patch on air can be cued too (as on an ATEM): on both rows
        a.send(Cmd::Act(Action::CueIndex(key)));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(rows(&a), (Some(id.clone()), Some(id.clone())), "on air and on preview");
        drop((a, b));
    }
}
