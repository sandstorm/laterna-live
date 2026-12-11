//! One switcher bus on its own thread: its patches (a folder), PGM and PVW, AUTO / CUT / FTB, the demo show,
//! its outputs (DeckLink, Syphon) and its own GL context. The context shares textures with the UI thread's:
//! every frame the bus copies the program and the preview into one of three texture slots and publishes it,
//! and the UI thread shows the newest slot in the multiview and the bus's output window. So a bus that loads
//! a patch (or renders a heavy one) stalls only itself.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::engine::Engine;
use crate::gl::{self, GLuint, Headless, ShareGroup};
use crate::mixer::{Mixer, RenderTarget};
use crate::output::Output;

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
}

pub enum Cmd {
    Act(Action),
    /// a patch of this bus was saved in the editor
    Saved(String),
    Quit,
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
    /// the bus stopped (an output failed): why
    pub error: Option<String>,
}

pub const SLOTS: usize = 3;

/// Triple-buffered frames: the bus writes a slot that is neither the newest nor the one being read.
#[derive(Default)]
pub struct SlotState {
    pub latest: Option<usize>,
    pub reading: Option<usize>,
    /// the slot holds a preview frame (PVW is not empty)
    pub has_pvw: [bool; SLOTS],
    pub seq: u64,
}

pub struct Frames {
    pub width: i32,
    pub height: i32,
    /// per slot: (program texture, preview texture), shared with the UI context
    pub textures: [(GLuint, GLuint); SLOTS],
    pub state: Mutex<SlotState>,
}

impl Frames {
    /// The newest slot, marked as being read until `release`.
    pub fn acquire(&self) -> Option<(usize, bool)> {
        let mut s = self.state.lock().unwrap();
        let i = s.latest?;
        s.reading = Some(i);
        Some((i, s.has_pvw[i]))
    }
    pub fn release(&self) {
        self.state.lock().unwrap().reading = None;
    }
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

/// A loaded patch rendering into its own target.
struct Source {
    name: String,
    engine: Engine,
    target: RenderTarget,
    start: Instant,
    /// restart at take: holds its first frame until taken
    held: bool,
    /// saved in the editor while on air and not reloaded there: reloaded once it is back on PVW
    stale: bool,
    ms: f64,
    logged: usize,
}

impl Source {
    fn render(&mut self) {
        let t = Instant::now();
        self.engine.loading = false;
        self.engine.fps_limit_slack_ms = 1.0;
        self.engine.frame(crate::CLOCK_BASE + self.start.elapsed().as_secs_f64());
        self.ms = t.elapsed().as_secs_f64() * 1000.0;
    }
    fn dispose(self, g: &gl::Gl) {
        self.target.delete(g);
    }
}

struct Show {
    next: f64,
    phase: u8,
    takes: usize,
}

/// Field order = drop order: sources and targets before the context.
struct Bus {
    pgm: Option<Source>,
    pvw: Option<Source>,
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
    /// restart at take: the patch that just went off air moved to PVW mid-run; it is loaded again (to hold its
    /// first frame) after the frame of the take is out
    rearm_pvw: bool,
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
}

impl Bus {
    #[allow(clippy::too_many_arguments)]
    fn new(spec: BusSpec, group: ShareGroup, s: BusSettings, make_outputs: MakeOutputs, entries: Vec<Entry>, log: Log, view: Arc<Mutex<BusView>>, tag: String) -> Result<Bus, String> {
        // the outputs first: a DeckLink mode decides the frame size
        let (outputs, (width, height)) = make_outputs(&spec.flags)?;
        let gl = Headless::new_shared(&group, width, height)?;
        let mixer = Mixer::new(&gl.gl)?;
        let mut slots = vec![];
        for _ in 0..SLOTS {
            slots.push((RenderTarget::new(&gl.gl, width, height)?, RenderTarget::new(&gl.gl, width, height)?));
        }
        let textures = [0, 1, 2].map(|i| (slots[i].0.texture, slots[i].1.texture));
        unsafe { (gl.gl.Finish)() };
        let frames = Arc::new(Frames { width, height, textures, state: Mutex::new(SlotState::default()) });
        let fps = outputs.iter().find_map(|o| o.frame_rate()).unwrap_or(s.fps);
        let mut b = Bus {
            pgm: None,
            pvw: None,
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
            rearm_pvw: false,
            reloaded_at: None,
            show: s.demo.then_some(Show { next: 1.0, phase: 0, takes: 0 }),
            started: Instant::now(),
            log,
            tag,
            view,
            fps: 0.0,
            fps_cfg: fps,
            frame: 0,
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
        let clocked = self.outputs.iter().any(|o| o.frame_rate().is_some());
        let start = Instant::now();
        let mut fps_count = 0;
        let mut fps_since = Instant::now();
        let mut last = Instant::now();
        'run: for k in 1u64.. {
            let guard = self.gl.turn();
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
                    Cmd::Quit => break 'run,
                }
            }
            if let Some(a) = self.show_step() {
                self.act(a);
            }
            let dt = last.elapsed().as_secs_f64();
            last = Instant::now();
            let res = self.frame(dt);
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
            }
            self.publish_view();
            let next = k as f64 / self.fps_cfg;
            let now = start.elapsed().as_secs_f64();
            if !clocked && next > now {
                std::thread::sleep(std::time::Duration::from_secs_f64(next - now));
            }
        }
        let _turn = self.gl.turn();
        for o in self.outputs.iter_mut() {
            o.close(&self.gl);
        }
        for s in [self.pgm.take(), self.pvw.take()].into_iter().flatten() {
            s.dispose(&self.gl.gl);
        }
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
        v.pgm = self.pgm.as_ref().map(|s| (s.name.clone(), s.ms));
        v.pvw = self.pvw.as_ref().map(|s| (s.name.clone(), s.ms, s.held));
        v.mix = mix;
        v.rate = self.rate;
        v.ftb = self.ftb;
        v.ftb_on = self.ftb_on;
        v.restart = self.restart_at_take;
        v.demo = self.show.is_some();
        v.fps = self.fps;
        v.reloaded = self.reloaded_at;
    }

    fn load(&mut self, i: usize) -> Option<Source> {
        let e = &self.entries[i];
        let t = Instant::now();
        let path = e.patch.to_string_lossy().into_owned();
        match crate::load_patch(&self.gl, &path, None) {
            Ok((mut engine, report)) => {
                let target = match RenderTarget::new(&self.gl.gl, self.width, self.height) {
                    Ok(t) => t,
                    Err(err) => {
                        self.say(format!("{}: {}", e.name, err));
                        return None;
                    }
                };
                engine.cgl.target_fbo = target.fbo;
                let note = (!report.unsupported.is_empty()).then(|| format!("unsupported: {}", report.unsupported.join(", ")));
                let name = e.name.clone();
                self.say(format!("loaded {} ({:.0} ms){}", name, t.elapsed().as_secs_f64() * 1000.0, note.as_ref().map(|n| format!(", {}", n)).unwrap_or_default()));
                self.entries[i].note = note;
                let mut s = Source { name, engine, target, start: Instant::now(), held: self.restart_at_take, stale: false, ms: 0.0, logged: 0 };
                s.render(); // the first frame (held sources keep it)
                Some(s)
            }
            Err(err) => {
                self.say(format!("{}: {}", e.name, err));
                self.entries[i].note = Some(err);
                None
            }
        }
    }

    /// Preview bus: the patch replaces what is cued (not during AUTO, the cued patch is going on air).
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
        if self.pvw.as_ref().is_some_and(|s| s.name == name) {
            return;
        }
        if let Some(s) = self.load(i) {
            if let Some(old) = self.pvw.replace(s) {
                old.dispose(&self.gl.gl);
            }
        }
    }

    /// Program bus: patch `i` straight on air (a hot cut). PVW stays, unless `i` is the cued patch: then it is a CUT.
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
            return self.swap();
        }
        if let Some(mut s) = self.load(i) {
            s.held = false;
            s.start = Instant::now();
            if let Some(old) = self.pgm.replace(s) {
                old.dispose(&self.gl.gl);
            }
            self.say(format!("on air: {} (program bus)", name));
        }
    }

    /// The take: PVW becomes PGM; a held source starts its time now.
    fn swap(&mut self) {
        if let Some(s) = self.pvw.as_mut().filter(|s| s.held) {
            s.held = false;
            s.start = Instant::now();
        }
        std::mem::swap(&mut self.pgm, &mut self.pvw);
        self.auto = None;
        self.rearm_pvw = self.pvw.as_ref().is_some_and(|s| self.restart_at_take || s.stale);
        let name = |s: &Option<Source>| s.as_ref().map_or("black".to_string(), |s| s.name.clone());
        self.say(format!("on air: {} (preview: {})", name(&self.pgm), name(&self.pvw)));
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
        let on_pvw = self.pvw.as_ref().is_some_and(|s| s.name == name);
        let on_pgm = self.pgm.as_ref().is_some_and(|s| s.name == name);
        if on_pgm && (!pgm_too || self.auto.is_some()) {
            if let Some(s) = self.pgm.as_mut() {
                s.stale = true;
            }
            self.say(format!("saved {} (on air: not reloaded now, but when it goes back to preview)", name));
        } else if on_pgm {
            if let Some(mut s) = self.load(i) {
                s.held = false;
                s.start = Instant::now();
                if let Some(old) = self.pgm.replace(s) {
                    old.dispose(&self.gl.gl);
                }
                self.say(format!("saved {}: reloaded on air", name));
            }
        }
        if on_pvw && self.auto.is_none() {
            if let Some(s) = self.load(i) {
                if let Some(old) = self.pvw.replace(s) {
                    old.dispose(&self.gl.gl);
                }
                self.reloaded_at = Some(Instant::now());
                self.say(format!("saved {}: reloaded on preview", name));
            }
        } else if !on_pgm {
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
                if self.pvw.is_some() || self.auto.is_some() {
                    self.say("CUT");
                    self.swap();
                }
            }
            Action::Auto => {
                if self.auto.is_none() && self.pvw.is_some() {
                    if self.rate <= 0.0 {
                        self.swap();
                    } else {
                        if let Some(s) = self.pvw.as_mut().filter(|s| s.held) {
                            s.held = false;
                            s.start = Instant::now();
                        }
                        self.say(format!("AUTO {:.2} s", self.rate));
                        self.auto = Some(Instant::now());
                    }
                }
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
                        self.reload_pvw(i);
                    } else if let Some(s) = self.pvw.as_mut().filter(|s| s.held) {
                        s.held = false;
                        s.start = Instant::now();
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
        let ftb_step = if self.rate <= 0.0 { 1.0 } else { dt / self.rate };
        self.ftb = if self.ftb_on { (self.ftb + ftb_step).min(1.0) } else { (self.ftb - ftb_step).max(0.0) };

        let mut lines = vec![];
        for s in [self.pgm.as_mut(), self.pvw.as_mut()].into_iter().flatten() {
            if !s.held {
                s.render();
            }
            if s.engine.log.len() > s.logged {
                lines.extend(s.engine.log[s.logged..].iter().map(|l| format!("{}: {}", s.name, l)));
                s.logged = s.engine.log.len();
            }
        }
        for l in lines {
            self.say(l);
        }
        // program: PGM * (1 - mix) + PVW * mix, then FTB
        let g = &self.gl.gl;
        let keep = (1.0 - self.ftb) as f32;
        let mut layers = vec![];
        if let Some(s) = &self.pgm {
            layers.push((s.target.texture, (1.0 - mix) as f32 * keep));
        }
        if let (Some(s), true) = (&self.pvw, self.auto.is_some()) {
            layers.push((s.target.texture, mix as f32 * keep));
        }
        let (w, h) = (self.width, self.height);
        self.mixer.weighted_sum(g, self.gl.fbo, w, h, &layers);
        self.frame += 1;
        for o in self.outputs.iter_mut() {
            o.present(&self.gl, self.frame)?;
        }

        // the slot for the UI: one that is neither the newest nor being read
        let slot = {
            let st = self.frames.state.lock().unwrap();
            (0..SLOTS).find(|i| Some(*i) != st.latest && Some(*i) != st.reading).unwrap_or(0)
        };
        let (pgm_t, pvw_t) = &self.slots[slot];
        unsafe {
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, self.gl.fbo);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, pgm_t.fbo);
            (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
            if let Some(s) = &self.pvw {
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, s.target.fbo);
                (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, pvw_t.fbo);
                (g.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST as u32);
            }
            (g.BindFramebuffer)(gl::FRAMEBUFFER, self.gl.fbo);
            // the other context reads these textures: they must be complete first
            (g.Finish)();
        }
        let mut st = self.frames.state.lock().unwrap();
        st.latest = Some(slot);
        st.has_pvw[slot] = self.pvw.is_some();
        st.seq += 1;
        drop(st);
        if std::mem::take(&mut self.rearm_pvw) && self.auto.is_none() {
            let stale = self.pvw.as_ref().is_some_and(|s| s.stale);
            if let Some(i) = self.pvw.as_ref().and_then(|s| self.entries.iter().position(|e| e.name == s.name)) {
                self.reload_pvw(i);
                if stale {
                    self.reloaded_at = Some(Instant::now());
                    let name = self.entries[i].name.clone();
                    self.say(format!("{}: saved while on air, reloaded on preview", name));
                }
            }
        }
        Ok(())
    }

    /// Patch `i` (the one on PVW) loaded again: a fresh start, holding its first frame when restart at take is on.
    fn reload_pvw(&mut self, i: usize) {
        if let Some(s) = self.load(i) {
            if let Some(old) = self.pvw.replace(s) {
                old.dispose(&self.gl.gl);
            }
        }
    }
}
