//! `live`: a vision mixer for patches, operated like a Blackmagic ATEM.
//!
//! The patches are the subfolders of `--folder` that hold a `patch.json` (assets resolve against that subfolder).
//! Two buses: PGM (on air: the output window, Syphon, DeckLink) and PVW (cued, running in the background).
//! CUT swaps them at once, AUTO dissolves PVW over PGM at the transition rate and then swaps them (the old
//! program sits in PVW afterwards, as on an ATEM), FTB fades the program to black (and its key to transparent).
//!
//! Screens: the output window (fullscreen on `--display`), a multiview window (PVW left with a green tally,
//! PGM right with a red one) and a terminal UI with the patch list. Keys work in all three:
//!   ↑/↓ select   Enter or 1-9: cue to PVW   Space: AUTO   C: CUT   B: FTB   +/-: rate
//!   R: restart at take (the cued patch holds its first frame and starts running when taken)
//!   D: demo on/off   S: rescan the folder   F: output window fullscreen   Q twice: quit
//! `--no-window` runs without the two windows (outputs: Syphon, DeckLink, --snap), paced at --fps.
//!
//! Demo mode (`--demo`): the switcher operates itself, looping through the folder: cue the next patch, AUTO
//! (every third take a CUT), hold, and after each round an FTB and back. Any key the operator presses ends it
//! (D starts it again). `--demo "<script>"` plays a fixed script instead, once: "0.5:2 1:space 2.2:snap 3:b"
//! presses those keys at those seconds (names: space, enter, up, down, or the key's character; `snap` writes
//! the multiview, PVW | PGM, to `--snap <dir>`/snap_N.png). `--seconds` quits after that long. Together with
//! `--no-window` this is the switcher's test.
//!
//! Patches load on the render thread: cueing one stalls the output for its load time.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

use crate::engine::Engine;
use crate::gl::{self, Headless, WindowSurface};
use crate::mixer::{Mixer, RenderTarget};
use crate::output::Output;

pub struct Options {
    pub folder: PathBuf,
    pub width: i32,
    pub height: i32,
    pub fullscreen: bool,
    /// output window display (index into the system's list); None = primary
    pub display: Option<usize>,
    pub vsync: bool,
    /// AUTO / FTB duration in seconds
    pub rate: f64,
    pub restart_at_take: bool,
    pub demo: Demo,
    pub snap_dir: Option<PathBuf>,
    /// --seconds: quit after this long
    pub seconds: Option<f64>,
    /// --no-window: outputs only, frames paced at `fps`
    pub no_window: bool,
    pub fps: f64,
}

pub enum Demo {
    Off,
    /// the built-in show, looping
    Show,
    /// (seconds, key) pressed at that time, once
    Script(Vec<(f64, String)>),
}

/// "0.5:2 1:space 2:snap" → [(0.5, "2"), (1, "space"), (2, "snap")]
pub fn parse_script(s: &str) -> Result<Vec<(f64, String)>, String> {
    let mut v = s
        .split_whitespace()
        .map(|item| {
            let (t, k) = item.split_once(':').ok_or(format!("--demo: {} (want seconds:key)", item))?;
            Ok((t.parse::<f64>().map_err(|_| format!("--demo: bad time in {}", item))?, k.to_string()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(v)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Up,
    Down,
    Cue,
    CueIndex(usize),
    Auto,
    Cut,
    Ftb,
    RateUp,
    RateDown,
    Restart,
    Rescan,
    Fullscreen,
    Demo,
    Snap,
    Quit,
}

struct Entry {
    name: String,
    patch: PathBuf,
    /// load error or unsupported ops, shown in the list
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
    /// render time of the last frame
    ms: f64,
    /// engine.log lines already shown
    logged: usize,
}

impl Source {
    fn render(&mut self, clock_base: f64) {
        let t = Instant::now();
        self.engine.loading = false;
        self.engine.fps_limit_slack_ms = 1.0;
        self.engine.frame(clock_base + self.start.elapsed().as_secs_f64());
        self.ms = t.elapsed().as_secs_f64() * 1000.0;
    }
    fn dispose(self, g: &gl::Gl) {
        self.target.delete(g);
    }
}

struct Windows {
    out_surface: WindowSurface,
    mv_surface: WindowSurface,
    out_window: Window,
    mv_window: Window,
    monitor: Option<MonitorHandle>,
}

/// Everything that needs the GL context. Field order = drop order: the patch engines and targets go before
/// the context, the windows after it.
struct Running {
    pgm: Option<Source>,
    pvw: Option<Source>,
    mixer: Mixer,
    multiview: RenderTarget,
    gl: Headless,
    windows: Option<Windows>,
    frame: u64,
}

/// The built-in demo show: where it is and when it does the next thing.
struct Show {
    next: f64,
    phase: u8,
    takes: usize,
}

struct App {
    opts: Options,
    outputs: Vec<Box<dyn Output>>,
    entries: Vec<Entry>,
    sel: usize,
    /// AUTO in progress since
    auto: Option<Instant>,
    /// FTB: target (on = black) and the current level 0..1
    ftb_on: bool,
    ftb: f64,
    restart_at_take: bool,
    quit_armed: Option<Instant>,
    quit: bool,
    show: Option<Show>,
    script: Vec<(f64, String)>,
    log: Arc<Mutex<VecDeque<String>>>,
    tui: Option<Tui>,
    /// keys from the windows (operator)
    pending: Vec<Action>,
    fps: f64,
    fps_count: u32,
    fps_since: Instant,
    last_step: Instant,
    last_tui: Instant,
    started: Instant,
    snaps: usize,
    running: Option<Running>,
    error: Option<String>,
}

pub fn run(mut opts: Options, outputs: Vec<Box<dyn Output>>) -> Result<(), String> {
    let entries = scan(&opts.folder)?;
    if entries.is_empty() {
        return Err(format!("{}: no subfolders with a patch.json", opts.folder.display()));
    }
    if opts.no_window && outputs.is_empty() && opts.snap_dir.is_none() {
        return Err("--no-window needs an output (--syphon, --decklink) or --snap".into());
    }
    let log = Arc::new(Mutex::new(VecDeque::new()));
    let (show, script) = match std::mem::replace(&mut opts.demo, Demo::Off) {
        Demo::Off => (None, vec![]),
        Demo::Show => (Some(Show { next: 1.0, phase: 0, takes: 0 }), vec![]),
        Demo::Script(s) => (None, s),
    };
    let no_window = opts.no_window;
    let restart_at_take = opts.restart_at_take;
    let mut app = App {
        opts,
        outputs,
        entries,
        sel: 0,
        auto: None,
        ftb_on: false,
        ftb: 0.0,
        restart_at_take,
        quit_armed: None,
        quit: false,
        show,
        script,
        log: log.clone(),
        tui: None,
        pending: vec![],
        fps: 0.0,
        fps_count: 0,
        fps_since: Instant::now(),
        last_step: Instant::now(),
        last_tui: Instant::now(),
        started: Instant::now(),
        snaps: 0,
        running: None,
        error: None,
    };
    if no_window {
        app.tui = Tui::start(log);
        let r = app.run_headless();
        app.tui = None; // restores the terminal and stderr
        return r.and(app.error.map_or(Ok(()), Err));
    }
    let event_loop = crate::window::event_loop()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    app.tui = Tui::start(log);
    let r = event_loop.run_app(&mut app).map_err(|e| e.to_string());
    app.tui = None;
    r?;
    app.error.map_or(Ok(()), Err)
}

impl App {
    fn say(&self, s: impl Into<String>) {
        let s = s.into();
        if self.tui.is_none() {
            eprintln!("{}", s);
        }
        let mut l = self.log.lock().unwrap();
        l.push_back(s);
        while l.len() > 200 {
            l.pop_front();
        }
    }

    fn init(&mut self, gl: Headless, windows: Option<Windows>) -> Result<(), String> {
        self.say(format!("renderer: {}", gl.gl.string(gl::RENDERER)));
        let mixer = Mixer::new(&gl.gl)?;
        let multiview = RenderTarget::new(&gl.gl, self.opts.width, self.opts.height / 2)?;
        let mut r = Running { pgm: None, pvw: None, mixer, multiview, gl, windows, frame: 0 };
        // as on a switcher after power-up: black on program, the first source on preview
        self.cue(&mut r, 0);
        self.started = Instant::now();
        self.last_step = Instant::now();
        self.running = Some(r);
        Ok(())
    }

    fn run_headless(&mut self) -> Result<(), String> {
        let gl = Headless::new(self.opts.width, self.opts.height)?;
        self.init(gl, None)?;
        let fps = self.outputs.iter().find_map(|o| o.frame_rate()).unwrap_or(self.opts.fps);
        let clocked = self.outputs.iter().any(|o| o.frame_rate().is_some());
        let start = Instant::now();
        for k in 1u64.. {
            self.step();
            if self.quit {
                break;
            }
            #[cfg(all(target_os = "macos", feature = "syphon"))]
            crate::syphon::pump(0.0);
            let next = k as f64 / fps;
            let now = start.elapsed().as_secs_f64();
            if !clocked && next > now {
                std::thread::sleep(std::time::Duration::from_secs_f64(next - now));
            }
        }
        self.close();
        Ok(())
    }

    fn open_windows(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let monitor = match self.opts.display {
            Some(i) => Some(el.available_monitors().nth(i).ok_or(format!("--display {}: no such display", i))?),
            None => el.primary_monitor().or_else(|| el.available_monitors().next()),
        };
        let (w, h) = (self.opts.width as f64, self.opts.height as f64);
        let fit = monitor.as_ref().map_or(1.0, |m| {
            let s = m.size().to_logical::<f64>(m.scale_factor());
            (s.width * 0.6 / w).min(s.height * 0.6 / h).min(1.0)
        });
        let mut attrs = Window::default_attributes().with_title("cables-native live — PGM").with_inner_size(LogicalSize::new(w * fit, h * fit));
        if self.opts.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(monitor.clone())));
        }
        let out_window = el.create_window(attrs).map_err(|e| e.to_string())?;
        out_window.set_cursor_visible(!self.opts.fullscreen);
        let mv_window = el
            .create_window(Window::default_attributes().with_title("cables-native live — PVW | PGM").with_inner_size(LogicalSize::new(960.0, 270.0)))
            .map_err(|e| e.to_string())?;
        let gl = Headless::for_windows(self.opts.width, self.opts.height, crate::window::native_display(&out_window)?)?;
        let out_surface = gl.create_window_surface(crate::window::native_window(&out_window)?, self.opts.vsync)?;
        // the output's vsync paces the loop; the multiview swaps without waiting
        let mv_surface = gl.create_window_surface(crate::window::native_window(&mv_window)?, false)?;
        self.init(gl, Some(Windows { out_surface, mv_surface, out_window, mv_window, monitor }))
    }

    fn load(&mut self, r: &Running, i: usize) -> Option<Source> {
        let e = &self.entries[i];
        let t = Instant::now();
        let path = e.patch.to_string_lossy().into_owned();
        match crate::load_patch(&r.gl, &path, None) {
            Ok((mut engine, report)) => {
                let target = match RenderTarget::new(&r.gl.gl, self.opts.width, self.opts.height) {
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
                let mut s = Source { name, engine, target, start: Instant::now(), held: self.restart_at_take, ms: 0.0, logged: 0 };
                s.render(crate::CLOCK_BASE); // the first frame (held sources keep it)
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
    fn cue(&mut self, r: &mut Running, i: usize) {
        if i >= self.entries.len() {
            return;
        }
        if self.auto.is_some() {
            self.say("AUTO in progress: cue after the transition");
            return;
        }
        if r.pgm.as_ref().is_some_and(|s| s.name == self.entries[i].name) {
            self.say(format!("{} is on air", self.entries[i].name));
            return;
        }
        if r.pvw.as_ref().is_some_and(|s| s.name == self.entries[i].name) {
            return;
        }
        if let Some(s) = self.load(r, i) {
            if let Some(old) = r.pvw.replace(s) {
                old.dispose(&r.gl.gl);
            }
        }
    }

    /// The take: PVW becomes PGM; a held source starts its time now.
    fn swap(&mut self, r: &mut Running) {
        if let Some(s) = r.pvw.as_mut().filter(|s| s.held) {
            s.held = false;
            s.start = Instant::now();
        }
        std::mem::swap(&mut r.pgm, &mut r.pvw);
        self.auto = None;
        let name = |s: &Option<Source>| s.as_ref().map_or("black".to_string(), |s| s.name.clone());
        self.say(format!("on air: {} (preview: {})", name(&r.pgm), name(&r.pvw)));
    }

    fn act(&mut self, r: &mut Running, a: Action) {
        if a != Action::Quit {
            self.quit_armed = None;
        }
        let n = self.entries.len();
        match a {
            Action::Up => self.sel = (self.sel + n - 1) % n.max(1),
            Action::Down => self.sel = (self.sel + 1) % n.max(1),
            Action::Cue => self.cue(r, self.sel),
            Action::CueIndex(i) => {
                if i < n {
                    self.sel = i;
                    self.cue(r, i);
                }
            }
            Action::Cut => {
                if r.pvw.is_some() || self.auto.is_some() {
                    self.say("CUT");
                    self.swap(r);
                }
            }
            Action::Auto => {
                if self.auto.is_none() && r.pvw.is_some() {
                    if self.opts.rate <= 0.0 {
                        self.swap(r);
                    } else {
                        if let Some(s) = r.pvw.as_mut().filter(|s| s.held) {
                            s.held = false;
                            s.start = Instant::now();
                        }
                        self.say(format!("AUTO {:.2} s", self.opts.rate));
                        self.auto = Some(Instant::now());
                    }
                }
            }
            Action::Ftb => {
                self.ftb_on = !self.ftb_on;
                self.say(if self.ftb_on { "FTB: to black" } else { "FTB: back" });
            }
            Action::RateUp => self.opts.rate = (self.opts.rate + 0.25).min(10.0),
            Action::RateDown => self.opts.rate = (self.opts.rate - 0.25).max(0.0),
            Action::Restart => {
                self.restart_at_take = !self.restart_at_take;
                if let Some(i) = r.pvw.as_ref().and_then(|s| self.entries.iter().position(|e| e.name == s.name)) {
                    if self.restart_at_take && self.auto.is_none() {
                        // the cued patch has been running: load it again to hold its first frame
                        if let Some(s) = self.load(r, i) {
                            if let Some(old) = r.pvw.replace(s) {
                                old.dispose(&r.gl.gl);
                            }
                        }
                    } else if let Some(s) = r.pvw.as_mut().filter(|s| s.held) {
                        s.held = false;
                        s.start = Instant::now();
                    }
                }
            }
            Action::Rescan => match scan(&self.opts.folder) {
                Ok(v) => {
                    let cur = self.entries.get(self.sel).map(|e| e.name.clone());
                    self.entries = v;
                    self.sel = cur.and_then(|c| self.entries.iter().position(|e| e.name == c)).unwrap_or(0);
                    self.say(format!("{} patches", self.entries.len()));
                }
                Err(e) => self.say(e),
            },
            Action::Fullscreen => {
                if let Some(w) = &r.windows {
                    let full = w.out_window.fullscreen().is_none();
                    w.out_window.set_fullscreen(full.then(|| Fullscreen::Borderless(w.monitor.clone())));
                    w.out_window.set_cursor_visible(!full);
                }
            }
            Action::Demo => {
                if self.show.take().is_some() {
                    self.say("demo off");
                } else {
                    self.show = Some(Show { next: self.started.elapsed().as_secs_f64() + 0.5, phase: 0, takes: 0 });
                    self.say("demo on");
                }
            }
            Action::Snap => self.snap(r),
            Action::Quit => match self.quit_armed {
                Some(t) if t.elapsed().as_secs_f64() < 3.0 => self.quit = true,
                _ => {
                    self.quit_armed = Some(Instant::now());
                    self.say("press Q again to quit");
                }
            },
        }
    }

    /// The built-in show's next move, if it is time.
    fn show_step(&mut self, r: &Running, now: f64) -> Option<Action> {
        let n = self.entries.len();
        let rate = self.opts.rate.max(0.0);
        let show = self.show.as_mut()?;
        if now < show.next || self.auto.is_some() {
            return None;
        }
        let (action, wait) = match show.phase {
            // cue the patch after the one on air
            0 => {
                let on_air = r.pgm.as_ref().and_then(|s| self.entries.iter().position(|e| e.name == s.name));
                let next = on_air.map_or(0, |i| (i + 1) % n);
                show.phase = 1;
                if r.pgm.is_some() && n < 2 {
                    (None, 1.0) // nothing else to cue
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

    /// Writes the multiview (PVW | PGM) to --snap <dir>/snap_N.png.
    fn snap(&mut self, r: &Running) {
        let Some(dir) = self.opts.snap_dir.clone() else { return self.say("snap: no --snap <dir>") };
        let (mw, mh) = (self.opts.width, self.opts.height / 2);
        let g = &r.gl.gl;
        self.snaps += 1;
        let mut px = vec![0u8; (mw * mh * 4) as usize];
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.PixelStorei)(gl::PACK_ALIGNMENT, 1);
            (g.ReadPixels)(0, 0, mw, mh, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut std::ffi::c_void);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.gl.fbo);
        }
        let flipped: Vec<u8> = px.chunks((mw * 4) as usize).rev().flatten().copied().collect();
        let file = dir.join(format!("snap_{}.png", self.snaps));
        match std::fs::write(&file, crate::png::encode_rgba(mw as u32, mh as u32, &flipped)) {
            Ok(()) => self.say(format!("snap: {}", file.display())),
            Err(e) => self.say(format!("{}: {}", file.display(), e)),
        }
    }

    /// One frame: input, transitions, the two buses, the program, outputs, multiview, windows, terminal.
    fn step(&mut self) {
        let Some(mut r) = self.running.take() else { return };
        let now = self.started.elapsed().as_secs_f64();
        if self.opts.seconds.is_some_and(|s| now >= s) {
            self.quit = true;
            self.running = Some(r);
            return;
        }
        // operator keys (they end the demo, except D itself)
        let mut keys = std::mem::take(&mut self.pending);
        if let Some(t) = &self.tui {
            keys.extend(t.keys.try_iter());
        }
        if self.show.is_some() && keys.iter().any(|a| *a != Action::Demo) {
            self.show = None;
            self.say("demo off (operator)");
        }
        for a in keys {
            self.act(&mut r, a);
        }
        // demo: the show or the script
        if let Some(a) = self.show_step(&r, now) {
            self.act(&mut r, a);
        }
        let mut snap = false;
        while self.script.first().is_some_and(|(t, _)| *t <= now) {
            let (_, k) = self.script.remove(0);
            let a = match k.as_str() {
                "snap" => {
                    snap = true; // after this frame's multiview
                    None
                }
                "space" => Some(Action::Auto),
                "enter" => Some(Action::Cue),
                "up" => Some(Action::Up),
                "down" => Some(Action::Down),
                k => k.chars().next().and_then(char_action),
            };
            if let Some(a) = a {
                self.act(&mut r, a);
            }
        }
        let dt = self.last_step.elapsed().as_secs_f64();
        self.last_step = Instant::now();

        // transition state
        let mut mix = 0.0;
        if let Some(t) = self.auto {
            mix = t.elapsed().as_secs_f64() / self.opts.rate.max(1e-6);
            if mix >= 1.0 {
                self.swap(&mut r);
                mix = 0.0;
            }
        }
        let ftb_step = if self.opts.rate <= 0.0 { 1.0 } else { dt / self.opts.rate };
        self.ftb = if self.ftb_on { (self.ftb + ftb_step).min(1.0) } else { (self.ftb - ftb_step).max(0.0) };

        // render the buses (the cued patch runs from cue unless held)
        for s in [r.pgm.as_mut(), r.pvw.as_mut()].into_iter().flatten() {
            if !s.held {
                s.render(crate::CLOCK_BASE);
            }
            if s.engine.log.len() > s.logged {
                let new: Vec<String> = s.engine.log[s.logged..].iter().map(|l| format!("{}: {}", s.name, l)).collect();
                s.logged = s.engine.log.len();
                for l in new {
                    self.say(l);
                }
            }
        }

        // program: PGM * (1 - mix) + PVW * mix, then FTB
        let g = &r.gl.gl;
        let keep = (1.0 - self.ftb) as f32;
        let mut layers = vec![];
        if let Some(s) = &r.pgm {
            layers.push((s.target.texture, (1.0 - mix) as f32 * keep));
        }
        if let (Some(s), true) = (&r.pvw, self.auto.is_some()) {
            layers.push((s.target.texture, mix as f32 * keep));
        }
        let (w, h) = (self.opts.width, self.opts.height);
        r.mixer.weighted_sum(g, r.gl.fbo, w, h, &layers);
        r.frame += 1;
        if let Some(e) = self.outputs.iter_mut().find_map(|o| o.present(&r.gl, r.frame).err()) {
            self.running = Some(r);
            self.error = Some(e);
            self.quit = true;
            return;
        }

        // multiview: PVW left (green tally, red while it dissolves on air), PGM right (red)
        let (mw, mh) = (w, h / 2);
        let b = (w / 320).max(2);
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.Viewport)(0, 0, mw, mh);
            (g.Enable)(gl::SCISSOR_TEST);
            let rect = |x: i32, y: i32, ww: i32, hh: i32, c: [f32; 3]| {
                (g.Scissor)(x, y, ww, hh);
                (g.ClearColor)(c[0], c[1], c[2], 1.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            };
            let pvw_tally = if self.auto.is_some() { [0.85, 0.1, 0.1] } else if r.pvw.is_some() { [0.1, 0.75, 0.2] } else { [0.25, 0.25, 0.25] };
            rect(0, 0, mw / 2, mh, pvw_tally);
            rect(mw / 2, 0, mw - mw / 2, mh, [0.85, 0.1, 0.1]);
            rect(b, b, mw / 2 - 2 * b, mh - 2 * b, [0.0, 0.0, 0.0]);
            rect(mw / 2 + b, b, mw - mw / 2 - 2 * b, mh - 2 * b, [0.0, 0.0, 0.0]);
            (g.Disable)(gl::SCISSOR_TEST);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, r.multiview.fbo);
            if let Some(s) = &r.pvw {
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, s.target.fbo);
                (g.BlitFramebuffer)(0, 0, w, h, b, b, mw / 2 - b, mh - b, gl::COLOR_BUFFER_BIT, gl::LINEAR as u32);
            }
            (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, r.gl.fbo);
            (g.BlitFramebuffer)(0, 0, w, h, mw / 2 + b, b, mw - b, mh - b, gl::COLOR_BUFFER_BIT, gl::LINEAR as u32);
            // the multiview is opaque: transparent program parts (FTB fades the key too) show as black
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.ColorMask)(0, 0, 0, 1);
            (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
            (g.ColorMask)(1, 1, 1, 1);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.gl.fbo);
        }
        if snap {
            self.snap(&r);
        }

        let mut res = Ok(());
        if let Some(win) = &r.windows {
            let size = win.out_window.inner_size();
            res = r.gl.present_from(&win.out_surface, size.width as i32, size.height as i32, r.gl.fbo, w, h);
            if res.is_ok() {
                let size = win.mv_window.inner_size();
                res = r.gl.present_from(&win.mv_surface, size.width as i32, size.height as i32, r.multiview.fbo, mw, mh);
            }
        }

        self.fps_count += 1;
        let el_s = self.fps_since.elapsed().as_secs_f64();
        if el_s >= 1.0 {
            self.fps = self.fps_count as f64 / el_s;
            self.fps_count = 0;
            self.fps_since = Instant::now();
        }
        if self.last_tui.elapsed().as_secs_f64() >= 1.0 / 15.0 {
            self.last_tui = Instant::now();
            self.draw_tui(&r);
        }
        self.running = Some(r);
        if let Err(e) = res {
            self.error = Some(e);
            self.quit = true;
        }
    }

    fn close(&mut self) {
        if let Some(mut r) = self.running.take() {
            for o in self.outputs.iter_mut() {
                o.close(&r.gl);
            }
            for s in [r.pgm.take(), r.pvw.take()].into_iter().flatten() {
                s.dispose(&r.gl.gl);
            }
        }
    }

    fn draw_tui(&mut self, r: &Running) {
        let Some(tui) = self.tui.as_mut() else { return };
        let mix = self.auto.map(|t| (t.elapsed().as_secs_f64() / self.opts.rate.max(1e-6)).min(1.0));
        let status = Status {
            folder: self.opts.folder.display().to_string(),
            entries: self.entries.iter().map(|e| (e.name.clone(), e.note.clone())).collect(),
            sel: self.sel,
            pgm: r.pgm.as_ref().map(|s| (s.name.clone(), s.ms)),
            pvw: r.pvw.as_ref().map(|s| (s.name.clone(), s.ms, s.held)),
            mix,
            rate: self.opts.rate,
            ftb: self.ftb,
            ftb_on: self.ftb_on,
            restart: self.restart_at_take,
            demo: self.show.is_some() || !self.script.is_empty(),
            fps: self.fps,
            size: (self.opts.width, self.opts.height),
            quit_armed: self.quit_armed.is_some(),
        };
        let log: Vec<String> = self.log.lock().unwrap().iter().cloned().collect();
        let _ = tui.term.draw(|f| draw(f, &status, &log));
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        if let Err(e) = self.open_windows(el) {
            self.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(out_id) = self.running.as_ref().and_then(|r| r.windows.as_ref()).map(|w| w.out_window.id()) else { return };
        match event {
            // closing a window is a quit request like Q (confirmed by a second one)
            WindowEvent::CloseRequested => self.pending.push(Action::Quit),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => {
                if let Some(a) = window_key(&logical_key) {
                    self.pending.push(a);
                }
            }
            WindowEvent::RedrawRequested if id == out_id => {
                self.step();
                if self.quit {
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(w) = self.running.as_ref().and_then(|r| r.windows.as_ref()) {
            w.out_window.request_redraw();
        }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.close();
    }
}

fn window_key(k: &Key) -> Option<Action> {
    Some(match k.as_ref() {
        Key::Named(NamedKey::ArrowUp) => Action::Up,
        Key::Named(NamedKey::ArrowDown) => Action::Down,
        Key::Named(NamedKey::Enter) => Action::Cue,
        Key::Named(NamedKey::Space) => Action::Auto,
        Key::Character(c) => return char_action(c.chars().next()?),
        _ => return None,
    })
}

fn char_action(c: char) -> Option<Action> {
    Some(match c.to_ascii_lowercase() {
        ' ' => Action::Auto,
        'c' => Action::Cut,
        'b' => Action::Ftb,
        '+' | '=' => Action::RateUp,
        '-' | '_' => Action::RateDown,
        'r' => Action::Restart,
        's' => Action::Rescan,
        'f' => Action::Fullscreen,
        'd' => Action::Demo,
        'p' => Action::Snap,
        'q' => Action::Quit,
        'k' => Action::Up,
        'j' => Action::Down,
        d @ '1'..='9' => Action::CueIndex(d as usize - '1' as usize),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Terminal UI

/// ratatui in the terminal; stderr goes into the log pane while it runs (restored on exit and on panic).
struct Tui {
    term: ratatui::DefaultTerminal,
    keys: Receiver<Action>,
    saved_stderr: i32,
}

impl Tui {
    fn start(log: Arc<Mutex<VecDeque<String>>>) -> Option<Tui> {
        use std::io::{BufRead, IsTerminal};
        use std::os::fd::FromRawFd;
        if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
            return None;
        }
        let term = ratatui::init();
        let saved_stderr = unsafe { libc::dup(2) };
        let mut fds = [0i32; 2];
        if unsafe { libc::pipe(fds.as_mut_ptr()) } == 0 {
            unsafe { libc::dup2(fds[1], 2) };
            unsafe { libc::close(fds[1]) };
            let reader = unsafe { std::fs::File::from_raw_fd(fds[0]) };
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(reader).lines().map_while(Result::ok) {
                    let mut l = log.lock().unwrap();
                    l.push_back(line);
                    while l.len() > 200 {
                        l.pop_front();
                    }
                }
            });
        }
        // a panic message must reach the terminal: stderr back first, then ratatui's hook restores the screen
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            unsafe { libc::dup2(saved_stderr, 2) };
            prev(info);
        }));
        let (tx, keys) = channel();
        std::thread::spawn(move || {
            use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
            while let Ok(ev) = event::read() {
                let Event::Key(k) = ev else { continue };
                if k.kind != KeyEventKind::Press {
                    continue;
                }
                let a = match k.code {
                    KeyCode::Up => Some(Action::Up),
                    KeyCode::Down => Some(Action::Down),
                    KeyCode::Enter => Some(Action::Cue),
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => Some(Action::Quit),
                    KeyCode::Char(c) => char_action(c),
                    _ => None,
                };
                if let Some(a) = a {
                    if tx.send(a).is_err() {
                        break;
                    }
                }
            }
        });
        Some(Tui { term, keys, saved_stderr })
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        unsafe { libc::dup2(self.saved_stderr, 2) };
        ratatui::restore();
    }
}

struct Status {
    folder: String,
    entries: Vec<(String, Option<String>)>,
    sel: usize,
    pgm: Option<(String, f64)>,
    pvw: Option<(String, f64, bool)>,
    mix: Option<f64>,
    rate: f64,
    ftb: f64,
    ftb_on: bool,
    restart: bool,
    demo: bool,
    fps: f64,
    size: (i32, i32),
    quit_armed: bool,
}

fn draw(f: &mut ratatui::Frame, s: &Status, log: &[String]) {
    use ratatui::layout::{Constraint, Layout};
    use ratatui::style::{Color, Modifier, Style};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph};

    let red = Style::new().fg(Color::White).bg(Color::Red).add_modifier(Modifier::BOLD);
    let green = Style::new().fg(Color::Black).bg(Color::Green).add_modifier(Modifier::BOLD);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let dim = Style::new().add_modifier(Modifier::DIM);
    let log_h = (f.area().height / 4).clamp(3, 10);
    let [main, log_area, keys] = Layout::vertical([Constraint::Min(6), Constraint::Length(log_h + 2), Constraint::Length(1)]).areas(f.area());
    let [list_area, status_area] = Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(main);

    let on_air = |n: &str| s.pgm.as_ref().is_some_and(|p| p.0 == n);
    let cued = |n: &str| s.pvw.as_ref().is_some_and(|p| p.0 == n);
    let items: Vec<ListItem> = s
        .entries
        .iter()
        .enumerate()
        .map(|(i, (name, note))| {
            let num = if i < 9 { format!("{} ", i + 1) } else { "  ".into() };
            let tag = if on_air(name) {
                Span::styled(" PGM ", red)
            } else if cued(name) && s.mix.is_some() {
                Span::styled(" PVW ", red)
            } else if cued(name) {
                Span::styled(" PVW ", green)
            } else {
                Span::raw("     ")
            };
            let mut spans = vec![Span::styled(num, dim), tag, Span::raw(format!(" {}", name))];
            if let Some(n) = note {
                spans.push(Span::styled(format!("  {}", n), Style::new().fg(Color::Yellow)));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();
    let list = List::new(items)
        .block(Block::bordered().title(format!(" {} ", s.folder)))
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol("▶ ");
    let mut state = ListState::default().with_selected(Some(s.sel));
    f.render_stateful_widget(list, list_area, &mut state);

    let bar = |p: f64, n: usize| {
        let k = (p.clamp(0.0, 1.0) * n as f64).round() as usize;
        format!("{}{}", "█".repeat(k), "░".repeat(n - k))
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled(" PGM ", red),
            Span::raw(format!(" {}", s.pgm.as_ref().map_or("black".into(), |p| format!("{}  {:.1} ms", p.0, p.1)))),
        ]),
        Line::from(vec![
            Span::styled(" PVW ", if s.mix.is_some() { red } else { green }),
            Span::raw(format!(
                " {}",
                s.pvw.as_ref().map_or("black".into(), |p| format!("{}  {}", p.0, if p.2 { "held at frame 1".into() } else { format!("{:.1} ms", p.1) }))
            )),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(" AUTO ", if s.mix.is_some() { red } else { bold }),
            Span::raw(format!(" rate {:.2} s  ", s.rate)),
            Span::raw(s.mix.map(|m| format!("{} {:3.0}%", bar(m, 12), m * 100.0)).unwrap_or_default()),
        ]),
        Line::from(vec![
            Span::styled(" FTB  ", if s.ftb_on || s.ftb > 0.0 { red } else { bold }),
            Span::raw(if s.ftb > 0.0 || s.ftb_on { format!(" {} {:3.0}%", bar(s.ftb, 12), s.ftb * 100.0) } else { " off".into() }),
        ]),
        Line::from(format!(" restart at take: {}", if s.restart { "ON" } else { "off" })),
        Line::from(vec![Span::styled(" DEMO ", if s.demo { Style::new().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD) } else { bold }), Span::raw(if s.demo { " running (any key stops it)" } else { " off" })]),
        Line::from(""),
        Line::from(Span::styled(format!(" output {}x{}  {:.1} fps", s.size.0, s.size.1, s.fps), dim)),
    ];
    if s.quit_armed {
        lines.push(Line::from(Span::styled(" press Q again to quit ", red)));
    }
    f.render_widget(Paragraph::new(lines).block(Block::bordered().title(" switcher ")), status_area);

    let tail: Vec<Line> = log.iter().rev().take(log_h as usize).rev().map(|l| Line::from(l.as_str())).collect();
    f.render_widget(Paragraph::new(tail).block(Block::bordered().title(" log ")), log_area);
    f.render_widget(
        Paragraph::new(" ↑↓ select  ⏎/1-9 cue  space AUTO  c CUT  b FTB  +/- rate  r restart at take  d demo  p snap  s rescan  f fullscreen  q quit").style(dim),
        keys,
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn script_is_parsed_and_sorted() {
        let s = super::parse_script("2:snap 0.5:2  1:space").unwrap();
        assert_eq!(s, vec![(0.5, "2".to_string()), (1.0, "space".to_string()), (2.0, "snap".to_string())]);
        assert!(super::parse_script("1-space").is_err());
        assert!(super::parse_script("x:space").is_err());
    }
}
