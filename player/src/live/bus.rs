//! One switcher bus on its own thread: its patches (a folder), PGM and PVW, AUTO / CUT / FTB, the demo show,
//! its outputs (DeckLink, Syphon, the output window) and its own GL context. Every patch renders on a thread of
//! its own (source.rs): loading one never stalls the program; the bus mixes the newest frames and presents them.
//! The context shares textures with the UI thread's: every frame the bus copies the program and the preview into
//! one of three texture slots and publishes it, and the UI thread shows the newest slot in the multiview.
//!
//! Two downstream keys (DSK) lie over the program, after the PGM/PVW mix: any patch of the bus, keyed by its
//! alpha (premultiplied), each with ON AIR (cut), AUTO (a fade at its own rate) and TIE (it goes on or off with
//! the next CUT / AUTO). FTB fades them too. The preview shows the DSKs that will be on after the next take.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::gl::{self, GLuint, Headless, ShareGroup, WindowSurface};
use crate::mixer::{Mixer, RenderTarget};
use crate::output::Output;

use super::slots::{Slots, SLOTS};
use super::source::{Retired, Source, Status};
use super::Action;

/// What a bus is: a name, a folder of patches and the flags its outputs are made from
/// (decklink, syphon, width, height, fps: the same as `live`'s command line).
pub struct BusSpec {
    pub name: String,
    pub folder: PathBuf,
    pub flags: HashMap<String, String>,
    /// an output window (HDMI) for this bus at start: (display, fullscreen)
    pub window: Option<(Option<usize>, bool)>,
}

/// Makes a bus's outputs and its frame size from its flags (main.rs: live_outputs + render_size).
pub type MakeOutputs = fn(&HashMap<String, String>) -> Result<(Vec<Box<dyn Output>>, (i32, i32)), String>;

pub struct BusSettings {
    pub rate: f64,
    pub restart_at_take: bool,
    pub demo: bool,
    pub fps: f64,
    /// swaps of the output window wait for the display (and pace the bus)
    pub vsync: bool,
}

/// A bus's output window (HDMI): made by the UI thread (windows live there), presented by the bus thread, so
/// the program reaches the display at the bus's pace whatever the UI does.
pub struct OutSurface {
    pub surface: WindowSurface,
    /// the window's size in pixels (w << 32 | h), kept current by the UI thread
    size: AtomicU64,
    /// its display's refresh rate in mHz (0: unknown), kept current by the UI thread
    refresh_mhz: AtomicU64,
}

impl OutSurface {
    pub fn new(surface: WindowSurface) -> OutSurface {
        OutSurface { surface, size: AtomicU64::new(0), refresh_mhz: AtomicU64::new(0) }
    }
    pub fn set_refresh(&self, mhz: u32) {
        self.refresh_mhz.store(mhz as u64, Ordering::Relaxed);
    }
    /// Swaps at every n-th refresh, so a 120 Hz display shows a 60 fps bus without rendering twice as often.
    fn interval(&self, fps: f64) -> i32 {
        let hz = self.refresh_mhz.load(Ordering::Relaxed) as f64 / 1000.0;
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
    /// a patch of this bus was saved in the editor
    Saved(String),
    /// the output window shown (presented by the bus from now on) or hidden (None)
    Window(Option<Arc<OutSurface>>),
    Quit,
}

pub const DSKS: usize = 2;

/// What the UI shows of a downstream key.
#[derive(Clone, Default)]
pub struct DskView {
    /// its patch
    pub src: Option<String>,
    /// on air (or fading on)
    pub on: bool,
    /// 0..1 now
    pub level: f64,
    pub tie: bool,
    pub rate: f64,
}

/// What the UI shows of a bus (the bus thread writes it every frame).
#[derive(Clone, Default)]
pub struct BusView {
    pub entries: Vec<(String, Option<String>)>,
    pub sel: usize,
    pub pgm: Option<(String, f64)>,
    pub pvw: Option<(String, f64, bool)>,
    pub mix: Option<f64>,
    pub rate: f64,
    pub ftb: f64,
    pub ftb_on: bool,
    pub restart: bool,
    pub demo: bool,
    pub fps: f64,
    /// when a save in the editor last reloaded the patch on PVW (the multiview shows RELOADED for a while)
    pub reloaded: Option<Instant>,
    /// patches loading (in the background)
    pub loading: Vec<String>,
    /// frames that came later than 1.5 frame periods (since start)
    pub late: u64,
    /// the longest frame interval of the last second, ms
    pub worst_ms: f64,
    /// the bus stopped (an output failed): why
    pub error: Option<String>,
    pub dsks: Vec<DskView>,
}

/// The bus's frames for the UI: triple-buffered (slots.rs; the slot's flag: it has a preview).
pub struct Frames {
    pub width: i32,
    pub height: i32,
    /// per slot: (program texture, preview texture), shared with the UI context
    pub textures: [(GLuint, GLuint); SLOTS],
    pub slots: Slots,
}

pub struct BusHandle {
    pub name: String,
    pub folder: PathBuf,
    pub frames: Arc<Frames>,
    pub view: Arc<Mutex<BusView>>,
    pub window: Option<(Option<usize>, bool)>,
    tx: Sender<Cmd>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl BusHandle {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
}

impl Drop for BusHandle {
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
    let mut l = log.lock().unwrap();
    l.push_back(s);
    while l.len() > 200 {
        l.pop_front();
    }
}

/// Starts the bus thread; returns once its context, outputs and frame textures exist (or failed).
pub fn start(spec: BusSpec, group: ShareGroup, settings: BusSettings, make_outputs: MakeOutputs, log: Log, prefix: bool) -> Result<BusHandle, String> {
    let entries = scan(&spec.folder)?;
    if entries.is_empty() {
        return Err(format!("{}: no subfolders with a patch.json", spec.folder.display()));
    }
    let (tx, rx) = channel();
    let (ready_tx, ready_rx) = channel::<Result<Arc<Frames>, String>>();
    let view = Arc::new(Mutex::new(BusView::default()));
    let (name, folder, window) = (spec.name.clone(), spec.folder.clone(), spec.window);
    let view2 = view.clone();
    let thread = std::thread::Builder::new()
        .name(format!("bus {}", spec.name))
        .spawn(move || {
            let tag = if prefix { format!("{}: ", spec.name) } else { String::new() };
            let guard = gl::serial();
            let bus = Bus::new(spec, group, settings, make_outputs, entries, log, view2, tag);
            if guard.is_some() {
                if let Ok(b) = &bus {
                    b.gl.release_current();
                }
            }
            drop(guard);
            let mut bus = match bus {
                Ok(b) => b,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(bus.frames.clone()));
            bus.run(rx);
        })
        .map_err(|e| e.to_string())?;
    let frames = ready_rx.recv().map_err(|_| format!("bus {}: thread ended", name))??;
    Ok(BusHandle { name, folder, frames, view, window, tx, thread: Some(thread) })
}

struct Entry {
    name: String,
    patch: PathBuf,
    note: Option<String>,
}

fn scan(folder: &Path) -> Result<Vec<Entry>, String> {
    let dir = std::fs::read_dir(folder).map_err(|e| format!("{}: {}", folder.display(), e))?;
    let mut v: Vec<Entry> = dir
        .flatten()
        .map(|d| d.path())
        .filter(|p| p.join("patch.json").is_file())
        .map(|p| Entry { name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), patch: p.join("patch.json"), note: None })
        .collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(v)
}

struct Show {
    next: f64,
    phase: u8,
    takes: usize,
}

/// Where a patch that is loading goes once it is ready.
#[derive(Clone, Copy, PartialEq)]
enum Dest {
    /// preview; `reloaded`: a save reloaded it (the multiview says so)
    Pvw { reloaded: bool },
    /// straight on air (hot cut, a save reloading the patch on air)
    Pgm,
    /// the source of downstream key k
    Dsk(usize),
}

impl Dest {
    /// a new load for the same place replaces the pending one
    fn same_place(self, o: Dest) -> bool {
        match (self, o) {
            (Dest::Pvw { .. }, Dest::Pvw { .. }) | (Dest::Pgm, Dest::Pgm) => true,
            (Dest::Dsk(a), Dest::Dsk(b)) => a == b,
            _ => false,
        }
    }
}

/// A downstream key.
struct Dsk {
    src: Option<Source>,
    /// on air, or the state a running fade ends in
    on: bool,
    level: f64,
    /// (start, from, to, seconds)
    fade: Option<(Instant, f64, f64, f64)>,
    tie: bool,
    rate: f64,
}

impl Default for Dsk {
    fn default() -> Dsk {
        Dsk { src: None, on: false, level: 0.0, fade: None, tie: false, rate: 1.0 }
    }
}

impl Dsk {
    fn cut(&mut self) {
        self.fade = None;
        self.on = !self.on;
        self.level = if self.on { 1.0 } else { 0.0 };
    }
    fn auto(&mut self, secs: f64) {
        if secs <= 0.0 {
            return self.cut();
        }
        self.on = !self.on;
        self.fade = Some((Instant::now(), self.level, if self.on { 1.0 } else { 0.0 }, secs));
    }
    fn step(&mut self) {
        if let Some((t, from, to, secs)) = self.fade {
            let p = t.elapsed().as_secs_f64() / secs;
            if p >= 1.0 {
                self.level = to;
                self.fade = None;
            } else {
                self.level = from + (to - from) * p;
            }
        }
    }
}

/// Field order = drop order: sources and targets before the context.
struct Bus {
    pgm: Option<Source>,
    pvw: Option<Source>,
    dsks: [Dsk; DSKS],
    /// patches loading on their threads, and where they go
    loading: Vec<(Source, Dest)>,
    retired: Retired,
    group: ShareGroup,
    mixer: Mixer,
    /// (fbo, program target, preview target) per slot, made in this context
    slots: Vec<(RenderTarget, RenderTarget)>,
    frames: Arc<Frames>,
    outputs: Vec<Box<dyn Output>>,
    gl: Headless,
    width: i32,
    height: i32,
    entries: Vec<Entry>,
    sel: usize,
    folder: PathBuf,
    auto: Option<Instant>,
    ftb_on: bool,
    ftb: f64,
    rate: f64,
    restart_at_take: bool,
    /// see BusView::reloaded
    reloaded_at: Option<Instant>,
    show: Option<Show>,
    started: Instant,
    log: Log,
    tag: String,
    view: Arc<Mutex<BusView>>,
    /// measured
    fps: f64,
    /// target when no output clocks the bus
    fps_cfg: f64,
    frame: u64,
    /// an output (DeckLink) clocks the bus
    clocked: bool,
    window: Option<Arc<OutSurface>>,
    vsync: bool,
    /// how long the last swap of the output window took (long: it waited for the display)
    swap_ms: f64,
    late: u64,
    worst_ms: f64,
    /// the last frame's parts, ms: commands (patch loads start here), waiting for the sources' frames, mix +
    /// outputs, output window swap, the copy for the UI
    parts: [f64; 5],
}

impl Bus {
    #[allow(clippy::too_many_arguments)]
    fn new(spec: BusSpec, group: ShareGroup, s: BusSettings, make_outputs: MakeOutputs, entries: Vec<Entry>, log: Log, view: Arc<Mutex<BusView>>, tag: String) -> Result<Bus, String> {
        // the outputs first: a DeckLink mode decides the frame size
        let (outputs, (width, height)) = make_outputs(&spec.flags)?;
        let gl = Headless::new_shared(&group, width, height)?;
        let group = gl.share_group();
        let mixer = Mixer::new(&gl.gl)?;
        let mut slots = vec![];
        for _ in 0..SLOTS {
            slots.push((RenderTarget::new(&gl.gl, width, height)?, RenderTarget::new(&gl.gl, width, height)?));
        }
        let textures = [0, 1, 2].map(|i| (slots[i].0.texture, slots[i].1.texture));
        unsafe { (gl.gl.Finish)() };
        let frames = Arc::new(Frames { width, height, textures, slots: Slots::default() });
        let clocked = outputs.iter().any(|o| o.frame_rate().is_some());
        let fps = outputs.iter().find_map(|o| o.frame_rate()).unwrap_or(s.fps);
        let mut b = Bus {
            pgm: None,
            pvw: None,
            dsks: Default::default(),
            loading: vec![],
            retired: Retired::default(),
            group,
            mixer,
            slots,
            frames,
            outputs,
            gl,
            width,
            height,
            entries,
            sel: 0,
            folder: spec.folder,
            auto: None,
            ftb_on: false,
            ftb: 0.0,
            rate: s.rate,
            restart_at_take: s.restart_at_take,
            reloaded_at: None,
            show: s.demo.then_some(Show { next: 1.0, phase: 0, takes: 0 }),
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
            late: 0,
            worst_ms: 0.0,
            parts: [0.0; 5],
        };
        b.say(format!("{}x{} on {}", width, height, b.gl.gl.string(gl::RENDERER)));
        // as on a switcher after power-up: black on program, the first source on preview
        b.cue(0);
        Ok(b)
    }

    fn say(&self, s: impl Into<String>) {
        say(&self.log, format!("{}{}", self.tag, s.into()));
    }

    fn run(&mut self, rx: Receiver<Cmd>) {
        let mut fps_count = 0;
        let mut fps_since = Instant::now();
        let mut last = Instant::now();
        let mut next = Instant::now();
        let mut worst = 0.0f64;
        let mut late_second = 0;
        let mut worst_parts = [0.0; 5];
        'run: loop {
            let guard = self.gl.turn();
            let t_cmds = Instant::now();
            for c in rx.try_iter() {
                match c {
                    Cmd::Act(a) => {
                        if self.show.is_some() && a != Action::Demo {
                            self.show = None;
                            self.say("demo off (operator)");
                        }
                        self.act(a)
                    }
                    Cmd::Saved(name) => self.reload_saved(&name),
                    Cmd::Window(w) => {
                        if w.is_none() {
                            // the window's surface is no longer this context's
                            self.gl.make_current_surfaceless();
                        }
                        self.window = w;
                    }
                    Cmd::Quit => break 'run,
                }
            }
            if let Some(a) = self.show_step() {
                self.act(a);
            }
            let cmds_ms = t_cmds.elapsed().as_secs_f64() * 1000.0;
            let dt = last.elapsed().as_secs_f64();
            last = Instant::now();
            // stutter: a frame later than 1.5 periods (after the first second: loading the first patch)
            let period = 1.0 / self.fps_cfg.max(1.0);
            if self.frame > 0 {
                if dt > worst {
                    // the interval that ends here holds the previous frame's work
                    worst_parts = self.parts;
                }
                worst = worst.max(dt);
                if dt > 1.5 * period && self.started.elapsed().as_secs_f64() > 1.0 {
                    self.late += 1;
                    late_second += 1;
                }
            }
            let res = self.frame(dt);
            self.parts[0] = cmds_ms;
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
            fps_count += 1;
            let el = fps_since.elapsed().as_secs_f64();
            if el >= 1.0 {
                self.fps = fps_count as f64 / el;
                fps_count = 0;
                fps_since = Instant::now();
                self.worst_ms = worst * 1000.0;
                if late_second > 0 {
                    let p = worst_parts;
                    self.say(format!(
                        "{} late frame{} in the last second ({:.0} fps; the longest {:.0} ms, the frame before it: commands {:.0}, waiting for the patches' frames {:.0}, mix + outputs {:.0}, output window {:.0}, copy for the multiview {:.0} ms)",
                        late_second,
                        if late_second == 1 { "" } else { "s" },
                        self.fps,
                        worst * 1000.0,
                        p[0],
                        p[1],
                        p[2],
                        p[3],
                        p[4]
                    ));
                }
                worst = 0.0;
                late_second = 0;
            }
            self.publish_view();
            // pacing: DeckLink's clock, or the output window's vsync (its swap waited), else the frame rate
            let vsynced = self.window.is_some() && self.vsync && !self.clocked && self.swap_ms > 2.0;
            if self.clocked || vsynced {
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
        }
        // the sources first (their threads need GL turns to free their objects), then this context's
        drop(self.pgm.take());
        drop(self.pvw.take());
        for d in self.dsks.iter_mut() {
            drop(d.src.take());
        }
        self.loading.clear();
        self.retired.join_all();
        let _turn = self.gl.turn();
        for o in self.outputs.iter_mut() {
            o.close(&self.gl);
        }
        self.frames.slots.delete(&self.gl.gl);
        for (a, b) in self.slots.drain(..) {
            a.delete(&self.gl.gl);
            b.delete(&self.gl.gl);
        }
    }

    fn publish_view(&self) {
        let mix = self.auto.map(|t| (t.elapsed().as_secs_f64() / self.rate.max(1e-6)).min(1.0));
        let mut v = self.view.lock().unwrap();
        if v.entries.len() != self.entries.len() || v.entries.iter().zip(&self.entries).any(|(a, b)| a.0 != b.name || a.1 != b.note) {
            v.entries = self.entries.iter().map(|e| (e.name.clone(), e.note.clone())).collect();
        }
        v.sel = self.sel;
        v.pgm = self.pgm.as_ref().map(|s| (s.name.clone(), s.ms()));
        v.pvw = self.pvw.as_ref().map(|s| (s.name.clone(), s.ms(), s.held()));
        v.loading = self.loading.iter().map(|(s, _)| s.name.clone()).collect();
        v.mix = mix;
        v.rate = self.rate;
        v.ftb = self.ftb;
        v.ftb_on = self.ftb_on;
        v.restart = self.restart_at_take;
        v.demo = self.show.is_some();
        v.fps = self.fps;
        v.reloaded = self.reloaded_at;
        v.late = self.late;
        v.worst_ms = self.worst_ms;
        v.dsks = self.dsks.iter().map(|d| DskView { src: d.src.as_ref().map(|s| s.name.clone()), on: d.on, level: d.level, tie: d.tie, rate: d.rate }).collect();
    }

    /// Starts loading patch `i` on its own thread, for `dest` (replacing a load for the same place).
    fn load(&mut self, i: usize, dest: Dest) {
        let e = &self.entries[i];
        // a key that is off waits at its first frame: it starts when it goes on air (its animation plays from the start)
        let held = match dest {
            Dest::Pvw { .. } => self.restart_at_take,
            Dest::Dsk(k) => !self.dsks[k].on,
            Dest::Pgm => false,
        };
        for k in (0..self.loading.len()).rev() {
            if self.loading[k].1.same_place(dest) {
                let (old, _) = self.loading.remove(k);
                self.retired.add(old);
            }
        }
        match Source::spawn(e.name.clone(), e.patch.to_string_lossy().into_owned(), self.group, (self.width, self.height), held, self.log.clone(), self.tag.clone()) {
            Ok(s) => self.loading.push((s, dest)),
            Err(err) => self.say(format!("{}: {}", e.name, err)),
        }
    }

    /// Loads that finished: to their place (a PVW one waits while AUTO takes the preview on air).
    fn land(&mut self) {
        let mut k = 0;
        while k < self.loading.len() {
            let status = self.loading[k].0.status();
            if status == Status::Loading || (status == Status::Ready && self.auto.is_some() && !matches!(self.loading[k].1, Dest::Dsk(_))) {
                k += 1;
                continue;
            }
            let (s, dest) = self.loading.remove(k);
            let i = self.entries.iter().position(|e| e.name == s.name);
            if let Status::Failed(err) = status {
                self.say(format!("{}: {}", s.name, err));
                if let Some(i) = i {
                    self.entries[i].note = Some(err);
                }
                self.retired.add(s);
                continue;
            }
            if let Some(i) = i {
                self.entries[i].note = s.note();
            }
            match dest {
                Dest::Pvw { reloaded } => {
                    if self.pgm.as_ref().is_some_and(|p| p.name == s.name) {
                        // went on air meanwhile
                        self.retired.add(s);
                        continue;
                    }
                    if reloaded {
                        self.reloaded_at = Some(Instant::now());
                    }
                    if let Some(old) = self.pvw.replace(s) {
                        self.retired.add(old);
                    }
                }
                Dest::Pgm => {
                    s.start();
                    let name = s.name.clone();
                    if let Some(old) = self.pgm.replace(s) {
                        self.retired.add(old);
                    }
                    if self.pvw.as_ref().is_some_and(|p| p.name == name) {
                        // the same patch was on preview: it is on air now
                        if let Some(old) = self.pvw.take() {
                            self.retired.add(old);
                        }
                    }
                    self.say(format!("on air: {}", name));
                }
                Dest::Dsk(k) => {
                    let d = &self.dsks[k];
                    if d.on && d.src.as_ref().is_some_and(|o| o.name == s.name && !o.held()) {
                        // went on air while its fresh copy loaded: the running one stays
                        self.retired.add(s);
                        continue;
                    }
                    if d.on {
                        s.start();
                    }
                    let name = s.name.clone();
                    if let Some(old) = self.dsks[k].src.replace(s) {
                        self.retired.add(old);
                    }
                    self.say(format!("DSK{}: {}", k + 1, name));
                }
            }
        }
        self.retired.reap();
    }

    /// Preview bus: the patch replaces what is cued once it is loaded (not during AUTO, the cued patch is going on air).
    fn cue(&mut self, i: usize) {
        if i >= self.entries.len() {
            return;
        }
        if self.auto.is_some() {
            return self.say("AUTO in progress: cue after the transition");
        }
        let name = self.entries[i].name.clone();
        if self.pgm.as_ref().is_some_and(|s| s.name == name) {
            return self.say(format!("{} is on air", name));
        }
        if self.pvw.as_ref().is_some_and(|s| s.name == name) || self.loading.iter().any(|(s, d)| s.name == name && matches!(d, Dest::Pvw { .. })) {
            return;
        }
        self.load(i, Dest::Pvw { reloaded: false });
    }

    /// Program bus: patch `i` straight on air (a hot cut, once loaded). PVW stays, unless `i` is the cued patch: then it is a CUT.
    fn program(&mut self, i: usize) {
        let name = self.entries[i].name.clone();
        if self.auto.is_some() {
            return self.say("AUTO in progress");
        }
        if self.pgm.as_ref().is_some_and(|s| s.name == name) {
            return;
        }
        if self.pvw.as_ref().is_some_and(|s| s.name == name) {
            self.say("CUT");
            self.cut_tied();
            return self.swap();
        }
        self.load(i, Dest::Pgm);
    }

    /// The take: PVW becomes PGM; a held source starts its time now.
    fn swap(&mut self) {
        if let Some(s) = self.pvw.as_ref().filter(|s| s.held()) {
            s.start();
        }
        std::mem::swap(&mut self.pgm, &mut self.pvw);
        self.auto = None;
        let name = |s: &Option<Source>| s.as_ref().map_or("black".to_string(), |s| s.name.clone());
        self.say(format!("on air: {} (preview: {})", name(&self.pgm), name(&self.pvw)));
        // the patch that went off air ran on: restart at take (or a save while it was on air) loads it again,
        // in the background; it replaces the running one on PVW once it is ready (unless something was cued)
        let rearm = self.pvw.as_ref().filter(|s| self.restart_at_take || s.stale).map(|s| (s.name.clone(), s.stale));
        if let Some((name, stale)) = rearm {
            let cued = self.loading.iter().any(|(_, d)| matches!(d, Dest::Pvw { .. }));
            if let (Some(i), false) = (self.entries.iter().position(|e| e.name == name), cued) {
                if stale {
                    self.say(format!("{}: saved while on air, reloading on preview", name));
                }
                self.load(i, Dest::Pvw { reloaded: stale });
            }
        }
    }

    /// A patch saved in the editor: reloaded where it is on preview (and on air when `pgm_too`).
    fn reload_saved(&mut self, name: &str) {
        let (name, pgm_too) = match name.strip_prefix("pgm:") {
            Some(n) => (n, true),
            None => (name, false),
        };
        if !self.entries.iter().any(|e| e.name == name) {
            if let Ok(v) = scan(&self.folder) {
                self.entries = v;
            }
        }
        let Some(i) = self.entries.iter().position(|e| e.name == name) else { return };
        for k in 0..DSKS {
            if self.dsks[k].src.as_ref().is_some_and(|s| s.name == name) {
                self.say(format!("saved {}: reloading on DSK{}", name, k + 1));
                self.load(i, Dest::Dsk(k));
            }
        }
        let on_pvw = self.pvw.as_ref().is_some_and(|s| s.name == name);
        let on_pgm = self.pgm.as_ref().is_some_and(|s| s.name == name);
        if on_pgm && (!pgm_too || self.auto.is_some()) {
            if let Some(s) = self.pgm.as_mut() {
                s.stale = true;
            }
            self.say(format!("saved {} (on air: not reloaded now, but when it goes back to preview)", name));
        } else if on_pgm {
            self.say(format!("saved {}: reloading on air", name));
            self.load(i, Dest::Pgm);
        }
        if on_pvw && self.auto.is_none() {
            self.say(format!("saved {}: reloading on preview", name));
            self.load(i, Dest::Pvw { reloaded: true });
        } else if !on_pgm && !self.dsks.iter().any(|d| d.src.as_ref().is_some_and(|s| s.name == name)) {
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
                    for d in self.dsks.iter_mut().filter(|d| d.tie && d.fade.is_some()) {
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
                        for d in self.dsks.iter_mut().filter(|d| d.tie) {
                            d.auto(rate);
                        }
                        if self.pvw.is_some() {
                            if let Some(s) = self.pvw.as_ref().filter(|s| s.held()) {
                                s.start();
                            }
                            self.auto = Some(Instant::now());
                        }
                    }
                }
            }
            Action::DskSource(k, i) if k < DSKS && i < n => {
                let name = &self.entries[i].name;
                let same = self.dsks[k].src.as_ref().is_some_and(|s| &s.name == name);
                if !same && !self.loading.iter().any(|(s, d)| *d == Dest::Dsk(k) && &s.name == name) {
                    self.load(i, Dest::Dsk(k));
                }
            }
            Action::DskCut(k) if k < DSKS => {
                self.dsks[k].cut();
                self.say(format!("DSK{} {}", k + 1, if self.dsks[k].on { "on air" } else { "off" }));
            }
            Action::DskAuto(k) if k < DSKS => {
                let d = &mut self.dsks[k];
                if d.fade.is_none() {
                    d.auto(d.rate);
                    self.say(format!("DSK{} AUTO {:.2} s ({})", k + 1, self.dsks[k].rate, if self.dsks[k].on { "on" } else { "off" }));
                }
            }
            Action::DskTie(k) if k < DSKS => self.dsks[k].tie = !self.dsks[k].tie,
            Action::DskRate(k, up) if k < DSKS => {
                let d = &mut self.dsks[k];
                d.rate = if up { (d.rate + 0.25).min(10.0) } else { (d.rate - 0.25).max(0.0) };
            }
            Action::Ftb => {
                self.ftb_on = !self.ftb_on;
                self.say(if self.ftb_on { "FTB: to black" } else { "FTB: back" });
            }
            Action::RateUp => self.rate = (self.rate + 0.25).min(10.0),
            Action::RateDown => self.rate = (self.rate - 0.25).max(0.0),
            Action::Restart => {
                self.restart_at_take = !self.restart_at_take;
                if let Some(i) = self.pvw.as_ref().and_then(|s| self.entries.iter().position(|e| e.name == s.name)) {
                    if self.restart_at_take && self.auto.is_none() {
                        // the cued patch has been running: load it again to hold its first frame
                        self.load(i, Dest::Pvw { reloaded: false });
                    } else if let Some(s) = self.pvw.as_ref().filter(|s| s.held()) {
                        s.start();
                    }
                }
            }
            Action::Rescan => match scan(&self.folder) {
                Ok(v) => {
                    let cur = self.entries.get(self.sel).map(|e| e.name.clone());
                    self.entries = v;
                    self.sel = cur.and_then(|c| self.entries.iter().position(|e| e.name == c)).unwrap_or(0);
                    self.say(format!("{} patches", self.entries.len()));
                }
                Err(e) => self.say(e),
            },
            Action::Demo => {
                if self.show.take().is_some() {
                    self.say("demo off");
                } else {
                    self.show = Some(Show { next: self.started.elapsed().as_secs_f64() + 0.5, phase: 0, takes: 0 });
                    self.say("demo on");
                }
            }
            // UI actions
            _ => {}
        }
    }

    /// A downstream key is tied to the next take.
    fn tied(&self) -> bool {
        self.dsks.iter().any(|d| d.tie)
    }

    /// A CUT: the tied downstream keys go on or off with it.
    fn cut_tied(&mut self) {
        for d in self.dsks.iter_mut().filter(|d| d.tie) {
            d.cut();
        }
    }

    /// The built-in show's next move, if it is time.
    fn show_step(&mut self) -> Option<Action> {
        let now = self.started.elapsed().as_secs_f64();
        let n = self.entries.len();
        let rate = self.rate.max(0.0);
        let on_air = self.pgm.as_ref().and_then(|s| self.entries.iter().position(|e| e.name == s.name));
        let has_pgm = self.pgm.is_some();
        let busy = self.auto.is_some();
        let show = self.show.as_mut()?;
        if now < show.next || busy {
            return None;
        }
        let (action, wait) = match show.phase {
            // cue the patch after the one on air
            0 => {
                let next = on_air.map_or(0, |i| (i + 1) % n);
                show.phase = 1;
                if has_pgm && n < 2 {
                    (None, 1.0)
                } else {
                    (Some(Action::CueIndex(next)), 1.5)
                }
            }
            // take: AUTO, every third take a CUT
            1 => {
                show.takes += 1;
                show.phase = if show.takes % n.max(1) == 0 { 2 } else { 0 };
                (Some(if show.takes % 3 == 0 { Action::Cut } else { Action::Auto }), rate + 4.0)
            }
            // after a round: fade to black and back
            2 => {
                show.phase = 3;
                (Some(Action::Ftb), rate + 1.5)
            }
            _ => {
                show.phase = 0;
                (Some(Action::Ftb), rate + 1.0)
            }
        };
        show.next = now + wait;
        action
    }

    /// One frame: transitions, the sources, the program into the context's framebuffer, the outputs, the slot.
    fn frame(&mut self, dt: f64) -> Result<(), String> {
        let mut mix = 0.0;
        if let Some(t) = self.auto {
            mix = t.elapsed().as_secs_f64() / self.rate.max(1e-6);
            if mix >= 1.0 {
                self.swap();
                mix = 0.0;
            }
        }
        for d in self.dsks.iter_mut() {
            d.step();
            // on air: a key waiting at its first frame starts now
            if let Some(s) = d.src.as_ref().filter(|s| d.on && s.held()) {
                s.start();
            }
        }
        // off air (faded out): a key that ran is loaded again, waiting at its first frame for the next time
        for k in 0..DSKS {
            let d = &self.dsks[k];
            let ran = d.src.as_ref().filter(|s| !d.on && d.fade.is_none() && !s.held()).map(|s| s.name.clone());
            if let Some(name) = ran {
                let reloading = self.loading.iter().any(|(_, dest)| *dest == Dest::Dsk(k));
                if let (Some(i), false) = (self.entries.iter().position(|e| e.name == name), reloading) {
                    self.load(i, Dest::Dsk(k));
                }
            }
        }
        let ftb_step = if self.rate <= 0.0 { 1.0 } else { dt / self.rate };
        self.ftb = if self.ftb_on { (self.ftb + ftb_step).min(1.0) } else { (self.ftb - ftb_step).max(0.0) };

        let t0 = Instant::now();
        // finished loads to their place; the sources render their next frame meanwhile (on their threads)
        self.land();
        self.frame += 1;
        // the program first: when the bus falls behind, the preview renders only every 4th frame (not during
        // AUTO: then it is going on air)
        let period = 1.0 / self.fps_cfg.max(1.0);
        let pvw_due = self.auto.is_some() || dt <= 1.25 * period || self.frame % 4 == 0;
        if let Some(s) = &self.pgm {
            s.tick(self.frame);
        }
        if let (Some(s), true) = (&self.pvw, pvw_due) {
            s.tick(self.frame);
        }
        for s in self.dsks.iter().filter_map(|d| d.src.as_ref()) {
            s.tick(self.frame);
        }
        // their newest frames: program = PGM * (1 - mix) + PVW * mix, then FTB
        let g = &self.gl.gl;
        let pgm_tex = self.pgm.as_ref().and_then(|s| s.acquire(g));
        let pvw_tex = self.pvw.as_ref().and_then(|s| s.acquire(g));
        let dsk_tex: Vec<Option<GLuint>> = self.dsks.iter().map(|d| d.src.as_ref().and_then(|s| s.acquire(g))).collect();
        let t_acq = t0.elapsed().as_secs_f64() * 1000.0;
        let keep = (1.0 - self.ftb) as f32;
        let mut layers = vec![];
        if let Some(t) = pgm_tex {
            layers.push((t, (1.0 - mix) as f32 * keep));
        }
        if let (Some(t), true) = (pvw_tex, self.auto.is_some()) {
            layers.push((t, mix as f32 * keep));
        }
        let (w, h) = (self.width, self.height);
        self.mixer.weighted_sum(g, self.gl.fbo, w, h, &layers);
        // the downstream keys over it
        let keys: Vec<(GLuint, f32)> = self.dsks.iter().zip(&dsk_tex).filter_map(|(d, t)| Some((((*t)?), d.level as f32 * keep))).collect();
        self.mixer.over(g, self.gl.fbo, w, h, &keys);
        let mut res = Ok(());
        for o in self.outputs.iter_mut() {
            res = o.present(&self.gl, self.frame);
            if res.is_err() {
                break;
            }
        }
        let t_out = t0.elapsed().as_secs_f64() * 1000.0;
        // the output window (HDMI): with vsync (unless DeckLink clocks the bus) the swap paces the bus
        if let (Some(win), true) = (&self.window, res.is_ok()) {
            let (ww, wh) = win.size();
            if ww > 0 && wh > 0 {
                let t = Instant::now();
                let interval = if self.vsync && !self.clocked { win.interval(self.fps_cfg) } else { 0 };
                res = self.gl.present_from(&win.surface, ww, wh, self.gl.fbo, w, h, Some(interval));
                self.swap_ms = t.elapsed().as_secs_f64() * 1000.0;
            }
        }

        let t_win = t0.elapsed().as_secs_f64() * 1000.0;
        // the slot for the UI: one that is neither the newest nor being read
        let slot = self.frames.slots.begin_write(g);
        let (pgm_t, pvw_t) = &self.slots[slot];
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, self.gl.fbo);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, pgm_t.fbo);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
        }
        if let Some(t) = pvw_tex {
            self.mixer.weighted_sum(g, pvw_t.fbo, w, h, &[(t, 1.0)]);
            // what the next take shows: the keys that stay on, and the tied ones switched
            let after: Vec<(GLuint, f32)> = self.dsks.iter().zip(&dsk_tex).filter(|(d, _)| d.on != d.tie).filter_map(|(_, t)| Some(((*t)?, 1.0))).collect();
            self.mixer.over(g, pvw_t.fbo, w, h, &after);
        }
        unsafe { (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo) };
        // fences, no glFinish: the UI's GPU waits for this frame, the sources' GPUs for these reads
        for src in [&self.pgm, &self.pvw].into_iter().flatten().chain(self.dsks.iter().filter_map(|d| d.src.as_ref())) {
            src.release(g);
        }
        self.frames.slots.publish(g, slot, pvw_tex.is_some());
        let t_end = t0.elapsed().as_secs_f64() * 1000.0;
        self.parts = [0.0, t_acq, t_out - t_acq, t_win - t_out, t_end - t_win];
        res
    }
}
