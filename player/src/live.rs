//! `live`: a vision mixer for patches, operated like a Blackmagic ATEM.
//!
//! The patches are the subfolders of `--folder` that hold a `patch.json` (assets resolve against that subfolder).
//! Two buses: PGM (on air: the output window, Syphon, DeckLink) and PVW (cued, running in the background).
//! CUT swaps them at once, AUTO dissolves PVW over PGM at the transition rate and then swaps them (the old
//! program sits in PVW afterwards, as on an ATEM), FTB fades the program to black (and its key to transparent).
//!
//! Screens: the switcher, i.e. a multiview window (PVW left with a green tally, PGM right with a red one) and a
//! terminal UI with the patch list. The output window is the operator's decision: O opens / hides it, F makes
//! it fullscreen on the display it is on (drag it there first); `--fullscreen` [`--display n`] or
//! `--output-window` open it at start. Keys work in the terminal and in both windows:
//!   ↑/↓ select   Enter or 1-9: cue to PVW (preview bus)   Ctrl+1-9: straight to PGM (program bus, a hot cut;
//!   PVW stays)   Space: AUTO   C: CUT   B: FTB   +/-: rate
//! Mouse in the terminal: click a patch to cue it, Ctrl+click to put it on air, click CUT / AUTO / FTB. Ctrl+digit
//! reaches the program only from terminals that report it (kitty keyboard protocol: kitty, WezTerm, iTerm2 with
//! CSI u, ...); macOS Terminal sends nothing for it. In the windows it always works.
//!   R: restart at take (the cued patch holds its first frame and starts running when taken)
//!   E: the selected patch in the editor (browser; also the edit label at the end of each row)
//!   D: demo on/off   S: rescan the folder   O: output window   F: its fullscreen   Q twice: quit
//! `--no-window` runs without the two windows (outputs: Syphon, DeckLink, --snap), paced at --fps.
//!
//! Demo mode (`--demo`): the switcher operates itself, looping through the folder: cue the next patch, AUTO
//! (every third take a CUT), hold, and after each round an FTB and back. Any key the operator presses ends it
//! (D starts it again). `--demo "<script>"` plays a fixed script instead, once: "0.5:2 1:space 2.2:snap 3:b"
//! presses those keys at those seconds (names: space, enter, up, down, ctrl+1..9, or the key's character; `snap` writes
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
    /// --output-window: open the output window (windowed) at start
    pub output_window: bool,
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
    /// the cables editor (browser page) on this address; None = off (--no-edit)
    pub edit: Option<String>,
    /// --edit-pgm: a patch saved in the editor also reloads when it is on air (else only on preview)
    pub edit_pgm: bool,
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
    /// open the patch in the editor (browser); None = the selected one
    Edit(Option<usize>),
    /// program bus: this patch straight on air
    Program(usize),
    Auto,
    Cut,
    Ftb,
    RateUp,
    RateDown,
    Restart,
    Rescan,
    Fullscreen,
    OutputWindow,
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
    mv_surface: WindowSurface,
    mv_window: Window,
    /// the output window, made on first open; closing hides it
    out: Option<(WindowSurface, Window)>,
    out_visible: bool,
    /// --display, for the fullscreen at start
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
    /// Ctrl held in a window (ModifiersChanged)
    ctrl: bool,
    /// output window: open (Some(true)) / hide (Some(false)) at the next chance (needs the event loop)
    want_output: Option<(bool, bool)>,
    fps: f64,
    fps_count: u32,
    fps_since: Instant,
    last_step: Instant,
    last_tui: Instant,
    started: Instant,
    snaps: usize,
    running: Option<Running>,
    error: Option<String>,
    editor: Option<crate::editor::Editor>,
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
        ctrl: false,
        want_output: None,
        fps: 0.0,
        fps_count: 0,
        fps_since: Instant::now(),
        last_step: Instant::now(),
        last_tui: Instant::now(),
        started: Instant::now(),
        snaps: 0,
        running: None,
        error: None,
        editor: None,
    };
    if let Some(addr) = app.opts.edit.clone() {
        let native = crate::ops::registry().keys().map(|k| k.to_string()).collect();
        match crate::editor::start(&addr, &app.opts.folder, native) {
            Ok(ed) => {
                app.say(format!("editor: {}  (open in a browser; saving reloads the patch on PVW)", ed.url));
                app.editor = Some(ed);
            }
            Err(e) => app.say(format!("editor off: {}", e)),
        }
    }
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
        let mv_window = el
            .create_window(Window::default_attributes().with_title("cables-native live — PVW | PGM").with_inner_size(LogicalSize::new(960.0, 270.0)))
            .map_err(|e| e.to_string())?;
        let gl = Headless::for_windows(self.opts.width, self.opts.height, crate::window::native_display(&mv_window)?)?;
        let mv_surface = gl.create_window_surface(crate::window::native_window(&mv_window)?, self.opts.vsync)?;
        self.init(gl, Some(Windows { mv_surface, mv_window, out: None, out_visible: false, monitor }))?;
        if self.opts.fullscreen || self.opts.output_window {
            self.want_output = Some((true, self.opts.fullscreen));
        }
        Ok(())
    }

    /// Opens (first time: creates) or hides the output window. Fullscreen goes to --display, else the primary.
    fn set_output(&mut self, el: &ActiveEventLoop, open: bool, fullscreen: bool) -> Result<(), String> {
        let (w, h) = (self.opts.width as f64, self.opts.height as f64);
        let Some(r) = self.running.as_mut() else { return Ok(()) };
        let Some(win) = r.windows.as_mut() else { return Ok(()) };
        if !open {
            if let Some((_, ow)) = &win.out {
                ow.set_fullscreen(None);
                ow.set_visible(false);
            }
            win.out_visible = false;
            return Ok(());
        }
        if win.out.is_none() {
            let m = win.monitor.clone().or_else(|| el.primary_monitor());
            let fit = m.as_ref().map_or(1.0, |m| {
                let s = m.size().to_logical::<f64>(m.scale_factor());
                (s.width * 0.5 / w).min(s.height * 0.5 / h).min(1.0)
            });
            let ow = el
                .create_window(Window::default_attributes().with_title("cables-native live — output").with_inner_size(LogicalSize::new(w * fit, h * fit)))
                .map_err(|e| e.to_string())?;
            let surface = r.gl.create_window_surface(crate::window::native_window(&ow)?, self.opts.vsync)?;
            win.out = Some((surface, ow));
        }
        let (_, ow) = win.out.as_ref().unwrap();
        ow.set_visible(true);
        if fullscreen {
            ow.set_fullscreen(Some(Fullscreen::Borderless(win.monitor.clone())));
        }
        ow.set_cursor_visible(!fullscreen);
        win.out_visible = true;
        Ok(())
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

    /// A patch saved in the editor: reloaded where it is on preview (and on air with --edit-pgm), from its
    /// first frame; elsewhere the next cue loads the new file anyway.
    fn reload_saved(&mut self, r: &mut Running, name: &str) {
        if !self.entries.iter().any(|e| e.name == name) {
            if let Ok(v) = scan(&self.opts.folder) {
                self.entries = v;
            }
        }
        let Some(i) = self.entries.iter().position(|e| e.name == name) else { return };
        let on_pvw = r.pvw.as_ref().is_some_and(|s| s.name == name);
        let on_pgm = r.pgm.as_ref().is_some_and(|s| s.name == name);
        if on_pgm && !self.opts.edit_pgm {
            self.say(format!("saved {} (on air: not reloaded; cue it again, or run with --edit-pgm)", name));
        } else if on_pgm && self.auto.is_none() {
            if let Some(mut s) = self.load(r, i) {
                s.held = false;
                s.start = Instant::now();
                if let Some(old) = r.pgm.replace(s) {
                    old.dispose(&r.gl.gl);
                }
                self.say(format!("saved {}: reloaded on air", name));
            }
        }
        if on_pvw && self.auto.is_none() {
            if let Some(s) = self.load(r, i) {
                if let Some(old) = r.pvw.replace(s) {
                    old.dispose(&r.gl.gl);
                }
                self.say(format!("saved {}: reloaded on preview", name));
            }
        } else if !on_pgm {
            self.say(format!("saved {}", name));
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

    /// Program bus: patch `i` straight on air (a hot cut; it loads first if it is not cued). PVW stays as it
    /// is, unless `i` is the cued patch: then it is a CUT.
    fn program(&mut self, r: &mut Running, i: usize) {
        let name = self.entries[i].name.clone();
        if self.auto.is_some() {
            return self.say("AUTO in progress");
        }
        if r.pgm.as_ref().is_some_and(|s| s.name == name) {
            return;
        }
        if r.pvw.as_ref().is_some_and(|s| s.name == name) {
            self.say("CUT");
            return self.swap(r);
        }
        if let Some(mut s) = self.load(r, i) {
            s.held = false;
            s.start = Instant::now();
            if let Some(old) = r.pgm.replace(s) {
                old.dispose(&r.gl.gl);
            }
            self.say(format!("on air: {} (program bus)", name));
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
            Action::Edit(i) => {
                let i = i.unwrap_or(self.sel);
                match (&self.editor, self.entries.get(i)) {
                    (Some(ed), Some(e)) => {
                        let url = format!("{}/edit/{}", ed.url, e.name.replace(' ', "%20"));
                        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                        match std::process::Command::new(opener).arg(&url).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
                            Ok(_) => self.say(format!("editor: {}", url)),
                            Err(err) => self.say(format!("editor: {} ({}: {})", url, opener, err)),
                        }
                    }
                    (None, _) => self.say("editor off (--no-edit, or not built: mise run editor:setup)"),
                    _ => {}
                }
            }
            Action::CueIndex(i) => {
                if i < n {
                    self.sel = i;
                    self.cue(r, i);
                }
            }
            Action::Program(i) => {
                if i < n {
                    self.sel = i;
                    self.program(r, i);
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
            Action::OutputWindow => {
                if let Some(w) = &r.windows {
                    self.want_output = Some((!w.out_visible, false));
                }
            }
            Action::Fullscreen => {
                if let Some(w) = &r.windows {
                    match (&w.out, w.out_visible) {
                        // fullscreen on the display the window is on now (the operator dragged it there)
                        (Some((_, ow)), true) => {
                            let full = ow.fullscreen().is_none();
                            ow.set_fullscreen(full.then(|| Fullscreen::Borderless(ow.current_monitor())));
                            ow.set_cursor_visible(!full);
                        }
                        _ => self.want_output = Some((true, true)),
                    }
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
            for input in t.input.try_iter() {
                keys.extend(match input {
                    Input::Key(a) => Some(a),
                    Input::Click { col, row, ctrl } => t.hits.at(col, row, ctrl),
                });
            }
        }
        if self.show.is_some() && keys.iter().any(|a| *a != Action::Demo) {
            self.show = None;
            self.say("demo off (operator)");
        }
        for a in keys {
            self.act(&mut r, a);
        }
        // patches saved in the editor
        let saved: Vec<String> = self.editor.as_ref().map(|e| e.saved.try_iter().collect()).unwrap_or_default();
        for name in saved {
            self.reload_saved(&mut r, &name);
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
                k if k.starts_with("ctrl+") => k[5..].parse::<usize>().ok().filter(|d| (1..=9).contains(d)).map(|d| Action::Program(d - 1)),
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
            // the output window's vsync paces the loop while it is open, else the multiview's
            let out_open = win.out_visible && win.out.is_some();
            if let (Some((surface, ow)), true) = (&win.out, out_open) {
                let size = ow.inner_size();
                res = r.gl.present_from(surface, size.width as i32, size.height as i32, r.gl.fbo, w, h, Some(self.opts.vsync));
            }
            if res.is_ok() {
                let size = win.mv_window.inner_size();
                res = r.gl.present_from(&win.mv_surface, size.width as i32, size.height as i32, r.multiview.fbo, mw, mh, Some(self.opts.vsync && !out_open));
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
            editor: self.editor.as_ref().map(|e| e.url.clone()),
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
        let mut hits = Hits::default();
        let _ = tui.term.draw(|f| hits = draw(f, &status, &log));
        tui.hits = hits;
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
        let Some((mv_id, out_id)) = self.running.as_ref().and_then(|r| r.windows.as_ref()).map(|w| (w.mv_window.id(), w.out.as_ref().map(|o| o.1.id()))) else {
            return;
        };
        match event {
            // closing the output window hides it; closing the multiview is a quit request like Q
            WindowEvent::CloseRequested if Some(id) == out_id => self.want_output = Some((false, false)),
            WindowEvent::CloseRequested => self.pending.push(Action::Quit),
            WindowEvent::ModifiersChanged(m) => self.ctrl = m.state().control_key() || m.state().super_key(),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => {
                if let Some(a) = window_key(&logical_key, self.ctrl) {
                    self.pending.push(a);
                }
            }
            WindowEvent::RedrawRequested if id == mv_id => {
                self.step();
                if self.quit {
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some((open, full)) = self.want_output.take() {
            match self.set_output(el, open, full) {
                Ok(()) => self.say(if open { "output window open" } else { "output window hidden" }),
                Err(e) => self.say(format!("output window: {}", e)),
            }
        }
        if let Some(w) = self.running.as_ref().and_then(|r| r.windows.as_ref()) {
            w.mv_window.request_redraw();
        }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.close();
    }
}

/// `ctrl`: Ctrl (or Cmd) held, Ctrl+digit is the program bus
fn window_key(k: &Key, ctrl: bool) -> Option<Action> {
    Some(match k.as_ref() {
        Key::Named(NamedKey::ArrowUp) => Action::Up,
        Key::Named(NamedKey::ArrowDown) => Action::Down,
        Key::Named(NamedKey::Enter) => Action::Cue,
        Key::Named(NamedKey::Space) => Action::Auto,
        Key::Character(c) => {
            let c = c.chars().next()?;
            return match (ctrl, c) {
                (true, d @ '1'..='9') => Some(Action::Program(d as usize - '1' as usize)),
                (true, _) => None,
                (false, c) => char_action(c),
            };
        }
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
        'o' => Action::OutputWindow,
        'd' => Action::Demo,
        'p' => Action::Snap,
        'q' => Action::Quit,
        'e' => Action::Edit(None),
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
    input: Receiver<Input>,
    /// where the last frame put the clickable things
    hits: Hits,
    saved_stderr: i32,
    enhanced_keys: bool,
}

enum Input {
    Key(Action),
    Click { col: u16, row: u16, ctrl: bool },
}

#[derive(Default)]
struct Hits {
    /// the list's inner area and its scroll offset
    list: ratatui::layout::Rect,
    offset: usize,
    entries: usize,
    /// rows end in an edit label
    edit: bool,
    buttons: Vec<(ratatui::layout::Rect, Action)>,
}

const EDIT_LABEL: &str = " edit ";

impl Hits {
    fn at(&self, col: u16, row: u16, ctrl: bool) -> Option<Action> {
        let inside = |r: &ratatui::layout::Rect| col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height;
        if let Some((_, a)) = self.buttons.iter().find(|(r, _)| inside(r)) {
            return Some(*a);
        }
        if inside(&self.list) {
            let i = (row - self.list.y) as usize + self.offset;
            if i < self.entries {
                if self.edit && col + EDIT_LABEL.len() as u16 >= self.list.x + self.list.width {
                    return Some(Action::Edit(Some(i)));
                }
                return Some(if ctrl { Action::Program(i) } else { Action::CueIndex(i) });
            }
        }
        None
    }
}

impl Tui {
    fn start(log: Arc<Mutex<VecDeque<String>>>) -> Option<Tui> {
        use std::io::{BufRead, IsTerminal};
        use std::os::fd::FromRawFd;
        if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
            return None;
        }
        let term = ratatui::init();
        use ratatui::crossterm::{event as ev, execute, terminal};
        let _ = execute!(std::io::stdout(), ev::EnableMouseCapture);
        // Ctrl+digit is only reported with the kitty keyboard protocol
        let enhanced_keys = terminal::supports_keyboard_enhancement().unwrap_or(false)
            && execute!(std::io::stdout(), ev::PushKeyboardEnhancementFlags(ev::KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)).is_ok();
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
        let (tx, input) = channel();
        std::thread::spawn(move || {
            use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
            while let Ok(ev) = event::read() {
                let i = match ev {
                    Event::Key(k) if k.kind == KeyEventKind::Press => {
                        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                        match k.code {
                            KeyCode::Up => Some(Action::Up),
                            KeyCode::Down => Some(Action::Down),
                            KeyCode::Enter => Some(Action::Cue),
                            KeyCode::Char('c') if ctrl => Some(Action::Quit),
                            KeyCode::Char(d @ '1'..='9') if ctrl => Some(Action::Program(d as usize - '1' as usize)),
                            KeyCode::Char(_) if ctrl => None,
                            KeyCode::Char(c) => char_action(c),
                            _ => None,
                        }
                        .map(Input::Key)
                    }
                    Event::Mouse(m) => match m.kind {
                        MouseEventKind::Down(MouseButton::Left) => Some(Input::Click { col: m.column, row: m.row, ctrl: m.modifiers.contains(KeyModifiers::CONTROL) }),
                        MouseEventKind::ScrollUp => Some(Input::Key(Action::Up)),
                        MouseEventKind::ScrollDown => Some(Input::Key(Action::Down)),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(i) = i {
                    if tx.send(i).is_err() {
                        break;
                    }
                }
            }
        });
        Some(Tui { term, input, hits: Hits::default(), saved_stderr, enhanced_keys })
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        unsafe { libc::dup2(self.saved_stderr, 2) };
        use ratatui::crossterm::{event as ev, execute};
        if self.enhanced_keys {
            let _ = execute!(std::io::stdout(), ev::PopKeyboardEnhancementFlags);
        }
        let _ = execute!(std::io::stdout(), ev::DisableMouseCapture);
        ratatui::restore();
    }
}

struct Status {
    folder: String,
    /// the editor's address, when it runs
    editor: Option<String>,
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

fn draw(f: &mut ratatui::Frame, s: &Status, log: &[String]) -> Hits {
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
    let [list_area, right] = Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(main);
    let [buttons_area, status_area] = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(right);
    let button_areas: [ratatui::layout::Rect; 3] = Layout::horizontal([Constraint::Ratio(1, 3); 3]).areas(buttons_area);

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
            if s.editor.is_some() {
                // right-aligned in the row (the highlight symbol takes 2 columns)
                let used: usize = spans.iter().map(|sp| sp.content.chars().count()).sum();
                let room = (list_area.width as usize).saturating_sub(4 + used + EDIT_LABEL.len());
                if room == 0 {
                    // a long note: cut it so the label stays at the end
                    if let Some(last) = spans.last_mut().filter(|_| note.is_some()) {
                        let keep = last.content.chars().count().saturating_sub(4 + used + EDIT_LABEL.len() - list_area.width as usize + 1);
                        last.content = last.content.chars().take(keep).collect::<String>().into();
                    }
                }
                let used: usize = spans.iter().map(|sp| sp.content.chars().count()).sum();
                spans.push(Span::raw(" ".repeat((list_area.width as usize).saturating_sub(4 + used + EDIT_LABEL.len()))));
                spans.push(Span::styled(EDIT_LABEL, Style::new().fg(Color::Black).bg(Color::Yellow)));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();
    let list = List::new(items)
        .block(Block::bordered().title(match &s.editor {
            Some(url) => Line::from(vec![Span::raw(format!(" {} ", s.folder)), Span::styled(format!(" editor {} ", url), Style::new().fg(Color::Yellow))]),
            None => Line::from(format!(" {} ", s.folder)),
        }))
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol("▶ ");
    let mut state = ListState::default().with_selected(Some(s.sel));
    f.render_stateful_widget(list, list_area, &mut state);
    let mut hits = Hits {
        list: ratatui::layout::Rect::new(list_area.x + 1, list_area.y + 1, list_area.width.saturating_sub(2), list_area.height.saturating_sub(2)),
        offset: state.offset(),
        entries: s.entries.len(),
        edit: s.editor.is_some(),
        buttons: vec![],
    };
    // the buttons, lit like on the panel
    let buttons = [
        ("CUT", Action::Cut, Style::new()),
        ("AUTO", Action::Auto, if s.mix.is_some() { red } else { Style::new() }),
        ("FTB", Action::Ftb, if s.ftb_on || s.ftb > 0.0 { red } else { Style::new() }),
    ];
    for ((label, action, style), area) in buttons.into_iter().zip(button_areas) {
        f.render_widget(Paragraph::new(Line::from(Span::styled(format!(" {} ", label), style.add_modifier(Modifier::BOLD))).centered()).block(Block::bordered()), area);
        hits.buttons.push((area, action));
    }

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
        Paragraph::new(" ↑↓ select  ⏎/1-9/click cue  ctrl+1-9/ctrl+click on air  space AUTO  c CUT  b FTB  +/- rate  r restart at take  e edit  d demo  p snap  s rescan  o output  f fullscreen  q quit").style(dim),
        keys,
    );
    hits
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
