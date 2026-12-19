//! `live`: a vision mixer for patches, operated like a Blackmagic ATEM, with one or more MEs.
//!
//! The scenes are one catalog for the whole show (show.rs): groups, each a folder of scenes (its subfolders holding
//! a `patch.json`, an ISF or Shadertoy file). An ME takes any of them, with its own PGM (on air) and PVW (cued), key layers, its own
//! outputs and its own render thread (me.rs): e.g. the LED wall over HDMI and the overlays (fill + key) over
//! DeckLink. The show clock (clock.rs) keeps the MEs in step; a patch used by two MEs of the same size renders
//! once. `--folder` makes one ME on one group; `--show <dir>` reads `<dir>/show.json` (main.rs).
//! CUT swaps PGM and PVW at once, AUTO dissolves PVW over PGM at the transition rate and then swaps them (the old
//! program sits in PVW afterwards, as on an ATEM), FTB fades the program to black (and its key to transparent).
//!
//! Everything that operates the switcher (the web page, the APC controller, the editor, a measuring run) sends
//! `Command`s and reads the `Snapshot` the shell here publishes (laterna-core's command.rs, snapshot.rs); the shell
//! alone carries them out. The operator's screen is a web page (laterna-control-web): the switcher prints its address with the PIN
//! (`http://<lan address>:8600/?pin=1234`), for a browser or an iPad. It also serves the cables editor. On the
//! show machine there is the multiview window (one row per ME: PVW left with a green tally, PGM right with a
//! red one, the active ME marked yellow on the left) and, per ME, an output window (O opens / hides it, F
//! makes it fullscreen on the display it is on; show.json `window` or `--fullscreen` / `--output-window` open
//! it at start). Keys in the windows act on the active ME:
//!   Tab: next ME   ↑/↓ select   Enter or 1-9: cue to PVW   Ctrl+1-9: straight to PGM (a hot cut; PVW stays)
//!   Space: AUTO   C: CUT   B: FTB   +/-: rate   E: the selected patch in the editor   D: automix   S: rescan
//!   P: snap   Q twice: quit   (restart on take is set per patch on the web page)
//! The terminal shows the log; Ctrl+C quits. `--no-window` runs without windows (outputs: Syphon, DeckLink,
//! --snap), the UI paced at --fps.
//!
//! Automix (`--demo` starts with it): an ME runs itself on the beat (automix.rs). The operator's own cues and takes go on as
//! usual: what they cue is next, what they take stays its time.
//! `--demo "<script>"` plays a fixed script instead, once: "0.5:2 1:space 2.2:snap 3:b 4:tab" presses those keys
//! at those seconds (names: space, enter, up, down, tab, ctrl+1..9, dsk1-auto …, bright-50 (the ME at 50 %), or the
//! key's character; `snap` writes the
//! multiview to `--snap <dir>`/snap_N.png). `--seconds` quits after that long. Together with `--no-window` this
//! is the switcher's test.
//!
//! Every patch renders on its own thread (source_thread.rs): loading one never stalls a program; each ME presents its
//! outputs, its output window included, from its own thread.

mod automix;
mod beat;
mod hue;
pub mod identify;
mod thumbnails;
pub mod measure;
pub mod me_config;
pub mod me;
pub mod clock;
pub mod show;
mod sources;
mod state;
mod controls;
mod costs;
mod outputs;
mod reopen;
pub use laterna_core::route;
pub mod decklink_wizard;
mod slots;
mod source_thread;
mod watchdog;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId, WindowLevel};

use laterna_base_gl::{self as gl, GLuint, OffscreenGlContext, WindowSurface};
use laterna_base_gl::RenderTarget;
use laterna_control_apc as apc;
use laterna_control_web as web;
use laterna_core::command::{Command, ControllerView, FaderView, KeyCommand, MeCommand, MeId, OutputCommand, RouteAnswer, RouteRequest, SceneId, ShowCommand, ValueCommand, WindowCommand};
use laterna_core::handle::{self, Owner};
use laterna_core::snapshot::{MeSnapshot, OutputWindow, OutputsView, SceneInfo, SetupView, Snapshot};
use me::{MeHandle, MeSettings, MeSpec, Cmd, MakeOutputs};
use serde_json::Value;

pub struct Options {
    pub mes: Vec<MeSpec>,
    /// the scenes' groups
    pub groups: Vec<laterna_core::show_config::Group>,
    /// what drives the show clock: "internal", an ME's name, or None (the ME with a DeckLink output, else the
    /// internal clock; with one ME that ME)
    pub clock: Option<String>,
    /// the show folder: the editor's root (an ME folder below it, or the one ME folder)
    pub root: PathBuf,
    pub make_outputs: MakeOutputs,
    pub vsync: bool,
    /// AUTO / FTB duration in seconds
    pub rate: f64,
    /// backgrounds restart on take too (keys do by default; laterna_core::show_state::PerFrame::restart)
    pub restart_at_take: bool,
    pub demo: Demo,
    pub snap_dir: Option<PathBuf>,
    /// --seconds: quit after this long
    pub seconds: Option<f64>,
    /// --no-window: outputs only
    pub no_window: bool,
    /// show.json "keepDisplayMode": an output's display is not switched to the show's mode
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub keep_display_mode: bool,
    /// program, preview and SEL as they were when the show last ran (--no-restore: black, the first patch on preview)
    pub restore: bool,
    /// --measure: every patch on air for a moment, then a table of how they run, and the end
    pub measure: Option<measure::Settings>,
    pub fps: f64,
    /// the web page (control surface + editor) on this address; None = off (--no-web)
    pub web: Option<String>,
    /// --pin (remembered); else the remembered one, or a random one the first time
    pub pin: Option<String>,
    /// the editor in the web page (--no-edit turns it off)
    pub edit: bool,
    /// a patch saved in the editor also reloads when it is on air (default; --no-edit-pgm: only on preview)
    pub edit_pgm: bool,
    /// the multiview window floats above other windows (default; --no-on-top; T toggles)
    pub on_top: bool,
    /// show.json, where the Outputs page saves the routing (None with --folder: changes last until quit)
    pub show_file: Option<PathBuf>,
    /// the DeckLink devices there are: (index, name, output modes), for the Outputs page
    pub devices: fn() -> Vec<(String, String, Vec<String>)>,
    /// the DeckLink wizard, for the Outputs page (None: built without DeckLink)
    pub wizard: Option<decklink_wizard::Wizard>,
}

pub enum Demo {
    Off,
    /// the built-in show, looping, on every ME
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

/// What a key in the windows or a --demo script does: a command, or something of the shell's own.
#[derive(Clone, Debug, PartialEq)]
enum KeyAction {
    /// for the active ME
    Me(MeCommand),
    /// the n-th scene (0..) to PVW, straight to PGM
    CueNth(usize),
    ProgramNth(usize),
    /// key k: the n-th scene as its source
    KeySourceNth(usize, usize),
    /// the scene under the cursor to PVW, the cursor up or down
    Cue,
    Up,
    Down,
    NextMe,
    Rescan,
    /// O / F: the output window of this ME (the one whose window the key was pressed in), else the active one's
    Window(Option<usize>, WindowCommand),
    OnTop,
    /// the scene under the cursor in the editor
    Edit,
    /// P: the multiview into --snap <dir>
    Capture,
    Quit,
    /// quit and start again (as after new MEs from the Outputs page)
    Restart,
}


/// The multiview: per ME a row of two tiles (PVW | PGM) this wide each, after the active-ME stripe.
pub(crate) const TILE_W: i32 = 640;
const STRIPE: i32 = 8;
/// the line under the pictures: tempo, beat, levels
const BEAT_H: i32 = 36;
/// The column right of the program: the ME's brightness.
const BRIGHT_W: i32 = 44;

/// What the UI thread has of an ME: the handle and framebuffers on its shared textures (per slot: pgm, pvw).
struct UiMe {
    h: MeHandle,
    read: Vec<(GLuint, GLuint)>,
    /// this frame's slot (pgm fbo, pvw fbo if any)
    cur: Option<(GLuint, Option<GLuint>)>,
    out: Option<OutWin>,
    monitor: Option<MonitorHandle>,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fps: f64,
    /// show.json gives the ME a frame rate of its own: the show's does not change it
    own_fps: bool,
    /// its output window goes fullscreen (show.json, and the display is there)
    full: bool,
}

struct OutWin {
    /// presented by the ME thread while visible
    surface: Arc<me::OutSurface>,
    window: Window,
    visible: bool,
    /// its display, switched to the show's mode while it is fullscreen
    #[cfg(target_os = "macos")]
    switched: Option<crate::display::Switched>,
}

/// Field order = drop order: the MEs (their threads end and free their GL objects) before the context.
struct Running {
    mes: Vec<UiMe>,
    multiview: RenderTarget,
    mv_size: (i32, i32),
    gl: OffscreenGlContext,
    mv_window: Option<(WindowSurface, Window)>,
}

/// The switcher on the UI thread: starts the MEs, the clock, the web page and the APC, runs the multiview and the
/// output windows (winit's application), carries out the commands and publishes the snapshot.
struct Shell {
    opts: Options,
    show: Option<show::Show>,
    /// the internal show clock, if that is what drives the show, its thread and its stop flag
    clock: Option<Arc<clock::Clock>>,
    clock_thread: Option<(std::thread::JoinHandle<()>, Arc<AtomicBool>)>,
    specs: Vec<MeSpec>,
    log: me::Log,
    /// the commands in, the snapshot out
    owner: Owner,
    /// the ME the keys and the page act on
    active: usize,
    /// per ME: the scene under the keys' cursor (catalog index)
    cursor: Vec<usize>,
    /// a patch saved in the editor reloads on air too (else only on PVW)
    reload_on_air: bool,
    /// the multiview window floats above other windows
    on_top: bool,
    /// per ME: its output window
    windows: Vec<OutputWindow>,
    /// the displays connected now, as show.json counts them
    displays: Vec<String>,
    /// the controller as it shows itself
    controller: ControllerView,
    /// the routing and the DeckLink wizard (the Outputs page)
    outputs: Option<Arc<outputs::Outputs>>,
    /// the MEs as show.json has them (for the Outputs page)
    show_mes: Option<Value>,
    /// quit and start again (me_config.rs)
    restart: bool,
    /// when the snapshot was last published
    published: Instant,
    running: Option<Running>,
    script: Vec<(f64, String)>,
    pending: Vec<KeyAction>,
    /// the APC Mini MK2 (looked for while the switcher runs)
    apc: Option<apc::Running>,
    /// http://127.0.0.1:<port> and the PIN, for E
    local_web: Option<(String, String)>,
    ctrl: bool,
    quit_armed: Option<Instant>,
    quit: bool,
    closed: bool,
    /// (ME, open, fullscreen) at the next chance (needs the event loop)
    want_output: Vec<(usize, bool, bool)>,
    /// (ME, open, on this display from now on), from the Outputs page
    want_windows: Vec<(usize, bool, Option<usize>)>,
    started: Instant,
    /// the multiview's next frame (it is drawn at MULTIVIEW_FPS, without waiting for the display: a swap that
    /// waits holds ANGLE's lock and would stall the MEs)
    next_mv: Instant,
    /// when the connected displays are listed again
    next_displays: Instant,
    /// the UI's frames (watchdog.rs)
    mark: Arc<std::sync::atomic::AtomicU64>,
    watchdog: Option<watchdog::Watchdog>,
    /// when the output windows' displays are looked at again (`check_displays`)
    #[cfg(target_os = "macos")]
    next_check: Instant,
    snaps: usize,
    /// P: taken in the next frame (with the GL lock)
    snap_pending: bool,
    error: Option<String>,
    /// the multiview window failed: when it is tried again
    mv_down: Option<Instant>,
    measure: Option<measure::Measure>,
    /// the beat's thread
    listener: Option<beat::Listener>,
    /// makes the missing pictures of the patches
    thumbnails: Option<thumbnails::Thumbnails>,
}

/// How often the snapshot is published at most while nothing is asked (the pages' and the controller's pace).
const PUBLISH: Duration = Duration::from_millis(30);

pub fn run(mut opts: Options) -> Result<(), String> {
    if opts.mes.is_empty() {
        return Err("no MEs".into());
    }
    crate::stop::install();
    if let Some(addr) = &opts.web {
        web::port_free(addr, Duration::from_secs(8))?;
    }
    let script = match std::mem::replace(&mut opts.demo, Demo::Off) {
        Demo::Script(s) => s,
        Demo::Show => {
            opts.demo = Demo::Show;
            vec![]
        }
        Demo::Off => vec![],
    };
    let specs = std::mem::take(&mut opts.mes);
    if !cfg!(test) {
        if let Some(f) = watchdog::open_log() {
            eprintln!("log: {}", f.display());
        }
    }
    let no_window = opts.no_window;
    let (_, owner) = handle::pair();
    let mut app = Shell {
        reload_on_air: opts.edit_pgm,
        on_top: opts.on_top,
        opts,
        show: None,
        clock: None,
        clock_thread: None,
        specs,
        log: Arc::new(Mutex::new(VecDeque::new())),
        owner,
        active: 0,
        cursor: vec![],
        windows: vec![],
        displays: vec![],
        controller: Default::default(),
        outputs: None,
        show_mes: None,
        restart: false,
        published: Instant::now(),
        running: None,
        script,
        pending: vec![],
        apc: None,
        local_web: None,
        ctrl: false,
        quit_armed: None,
        quit: false,
        closed: false,
        want_output: vec![],
        want_windows: vec![],
        started: Instant::now(),
        next_mv: Instant::now(),
        next_displays: Instant::now(),
        mark: Default::default(),
        watchdog: None,
        #[cfg(target_os = "macos")]
        next_check: Instant::now(),
        snaps: 0,
        snap_pending: false,
        error: None,
        mv_down: None,
        measure: None,
        listener: None,
        thumbnails: None,
    };
    if no_window {
        let r = app.run_headless();
        app.close();
        return r.and(app.error.map_or(Ok(()), Err));
    }
    let event_loop = crate::window::event_loop()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let r = event_loop.run_app(&mut app).map_err(|e| e.to_string());
    app.close();
    r?;
    app.error.map_or(Ok(()), Err)
}

impl Shell {
    fn say(&self, s: impl Into<String>) {
        me::say(&self.log, s.into());
    }

    /// Starts the MEs (sharing textures with `gl`), the multiview and the web page.
    fn init(&mut self, gl: OffscreenGlContext, mv_window: Option<(WindowSurface, Window)>, el: Option<&ActiveEventLoop>) -> Result<(), String> {
        crate::display::stay_awake();
        if let Some(n) = me_config::note() {
            self.say(n);
        }
        let renderer = gl.gl.string(gl::RENDERER);
        self.say(format!("renderer: {}", renderer));
        // ANGLE on its OpenGL backend breaks with contexts used from several threads at once: take turns there
        // (LATERNA_GL_SERIAL=1 / 0 forces it on / off)
        let serial = match std::env::var("LATERNA_GL_SERIAL").as_deref() {
            Ok("1") => true,
            Ok("0") => false,
            _ => renderer.contains("ANGLE") && renderer.contains("OpenGL"),
        };
        gl::SERIALIZE.store(serial, Ordering::Relaxed);
        if serial {
            self.say("GL serialized: the MEs take turns on the GPU (ANGLE OpenGL backend)");
        }
        let group = gl.share_group();
        let multi = self.specs.len() > 1;
        // the routing as show.json / the command line gave it (the Outputs page shows and changes it)
        let mut routes: Vec<route::Route> = self.specs.iter().flat_map(|s| s.routes.iter().cloned()).collect();
        let legacy: Vec<(String, std::path::PathBuf)> = self.specs.iter().filter_map(|s| Some((s.name.clone(), s.folder.clone()?))).collect();
        let show = show::Show::open(self.opts.root.clone(), self.opts.groups.clone(), self.opts.restart_at_take, &legacy)?;
        let groups = show.catalog.groups().len();
        self.say(format!("{} scenes in {} group{}", show.catalog.scenes().len(), groups, if groups == 1 { "" } else { "s" }));
        show.state.measuring.store(self.opts.measure.is_some(), Ordering::Relaxed);
        if !self.opts.restore {
            show.state.forget_last();
        }
        self.show = Some(show.clone());
        // the show clock: an ME drives it, or a thread
        let clock = Arc::new(clock::Clock::default());
        let master = match self.opts.clock.as_deref() {
            Some("internal") => None,
            Some(name) => Some(self.specs.iter().position(|s| s.name == name).ok_or(format!("clock: no ME {}", name))?),
            None if self.specs.len() == 1 => Some(0),
            None => self.specs.iter().position(|s| s.routes.iter().any(|r| r.on && matches!(r.sink, route::Sink::DeckLink(_)))),
        };
        match master {
            Some(m) => self.say(format!("show clock: ME {}", self.specs[m].name)),
            None => {
                let stop = Arc::new(AtomicBool::new(false));
                self.clock = Some(clock.clone());
                self.clock_thread = Some((clock.run_internal(self.opts.fps, stop.clone()), stop));
                self.say(format!("show clock: internal, {} fps", self.opts.fps));
            }
        }
        let mut mes = vec![];
        for (reader, spec) in std::mem::take(&mut self.specs).into_iter().enumerate() {
            // a display that is not connected (the show's HDMI output on a laptop alone): a plain window on the main
            // display instead, so the show still starts
            let mut missing = false;
            let monitor = match (spec.window, el) {
                (Some((Some(i), _)), Some(el)) => match el.available_monitors().nth(i) {
                    Some(m) => Some(m),
                    None => {
                        self.say(format!("{}: display {} is not connected: output window on the main display, not fullscreen", spec.name, i));
                        missing = true;
                        el.primary_monitor().or_else(|| el.available_monitors().next())
                    }
                },
                (_, Some(el)) => el.primary_monitor().or_else(|| el.available_monitors().next()),
                _ => None,
            };
            let settings = MeSettings {
                rate: self.opts.rate,
                automix: matches!(self.opts.demo, Demo::Show),
                fps: spec.config.fps.unwrap_or(self.opts.fps),
                vsync: self.opts.vsync,
                show: show.for_me(),
                clock: clock.clone(),
                master: master == Some(reader),
                reader,
            };
            let fps = settings.fps;
            let own_fps = spec.config.fps.is_some();
            let name = spec.name.clone();
            let off = spec.routes.iter().any(|r| r.sink == route::Sink::Window && !r.on);
            let h = me::start(spec, group, settings, self.opts.make_outputs, self.log.clone(), multi).map_err(|e| format!("ME {}: {}", name, e))?;
            // framebuffers in this context on the ME's textures
            let _turn = gl.turn();
            let mut read = vec![];
            for &(pgm, pvw) in &h.frames.textures {
                read.push((wrap_texture(&gl.gl, pgm)?, wrap_texture(&gl.gl, pvw)?));
            }
            let full = h.window.is_some_and(|w| w.1) && !missing;
            let open = h.window.is_some() && !off;
            if open {
                self.want_output.push((mes.len(), true, full));
            }
            for r in routes.iter_mut().filter(|r| r.sink == route::Sink::Window && r.me == h.name) {
                r.on = open;
            }
            self.windows.push(OutputWindow { open: open && el.is_some(), has: h.window.is_some(), display: h.window.and_then(|w| w.0) });
            // the brightness it had
            h.send(Cmd::Me(MeCommand::Brightness(show.state.brightness(&h.name) as f32)));
            mes.push(UiMe { h, read, cur: None, out: None, monitor, fps, own_fps, full });
        }
        let mv_h: i32 = mes.iter().map(|b| tile_h(b.h.frames.width, b.h.frames.height)).sum();
        let mv_size = (STRIPE + 2 * TILE_W + BRIGHT_W, mv_h.max(1) + BEAT_H);
        let multiview = {
            let _turn = gl.turn();
            RenderTarget::new(&gl.gl, mv_size.0, mv_size.1)?
        };
        if let Some((_, w)) = &mv_window {
            let _ = w.request_inner_size(LogicalSize::new(960.0, 960.0 * mv_size.1 as f64 / mv_size.0 as f64));
        }

        if let Some(s) = self.opts.measure.take() {
            // the ME with the largest picture, with an output window: as demanding as it gets
            let me = (0..mes.len()).max_by_key(|&i| mes[i].h.frames.width as i64 * mes[i].h.frames.height as i64).unwrap_or(0);
            if el.is_some() && mes[me].h.window.is_none() {
                self.want_output.push((me, true, false));
            }
            self.measure = Some(measure::Measure::new(me, s, &show.catalog.scenes())?);
        }
        self.listener = Some(beat::listen(show.beat.clone()));
        self.cursor = vec![0; mes.len()];
        self.show_mes = self.opts.show_file.as_deref().and_then(laterna_store_folder::show_file::mes_summary);
        let outputs = Arc::new(outputs::Outputs {
            mes: mes.iter().map(|b| (b.h.name.clone(), b.h.sender())).collect(),
            routes: Mutex::new(routes),
            show_file: self.opts.show_file.clone(),
            wizard: self.opts.wizard,
            setup: Default::default(),
            log: self.log.clone(),
        });
        self.outputs = Some(outputs);
        self.running = Some(Running { mes, multiview, mv_size, gl, mv_window });
        // the first snapshot before anyone reads one
        self.publish();
        let log = self.log.clone();
        self.apc = Some(apc::start(self.owner.handle(), move |s| me::say(&log, s)));

        // the web page: control surface + editor
        if let Some(addr) = self.opts.web.clone() {
            let editor: Option<web::Fallback> = if self.opts.edit {
                let native = crate::ops::registry().keys().map(|k| k.to_string()).collect();
                match laterna_control_editor::Backend::new(&self.opts.root, native, crate::paths::config_file("editor-settings.json"), self.owner.handle()) {
                    Ok(b) => Some(Box::new(move |req| b.handle(req))),
                    Err(e) => {
                        self.say(format!("editor off: {}", e));
                        None
                    }
                }
            } else {
                None
            };
            // (a measuring run measures, and tests have no player to render with)
            if self.opts.edit && !show.state.measuring.load(Ordering::Relaxed) && !cfg!(test) {
                let r = self.running.as_ref().unwrap();
                let sizes = r.mes.iter().map(|b| (b.h.name.clone(), (b.h.frames.width, b.h.frames.height))).collect();
                self.thumbnails = Some(thumbnails::start(show.catalog.clone(), self.opts.root.clone(), sizes, self.owner.handle(), self.log.clone()));
            }
            let pin = web::persistent_pin(self.opts.pin.clone(), crate::paths::config_file("switcher-pin"));
            let config = web::Config {
                addr,
                pin: pin.clone(),
                root: self.opts.root.clone(),
                editor,
                devices: self.opts.devices,
                syphon: cfg!(all(target_os = "macos", feature = "syphon")),
                saves: self.opts.show_file.is_some(),
            };
            match web::start(config, self.owner.handle()) {
                Ok((url, port)) => {
                    self.say(format!("control: {}   (browser / iPad; the PIN is in the address)", url));
                    self.local_web = Some((format!("http://127.0.0.1:{}", port), pin));
                }
                Err(e) => self.say(format!("web page off: {}", e)),
            }
        }
        self.started = Instant::now();
        let r = self.running.as_ref().unwrap();
        let mut watched: Vec<watchdog::Watched> = r.mes.iter().map(|b| watchdog::Watched { name: b.h.name.clone(), mark: b.h.frames.mark.clone(), view: Some(b.h.view.clone()) }).collect();
        watched.push(watchdog::Watched { name: "multiview and control".into(), mark: self.mark.clone(), view: None });
        self.watchdog = Some(watchdog::start(watched, self.log.clone()));
        me_config::started();
        Ok(())
    }

    fn run_headless(&mut self) -> Result<(), String> {
        let gl = OffscreenGlContext::new(16, 16)?;
        self.init(gl, None, None)?;
        let fps = self.opts.fps;
        let start = Instant::now();
        for k in 1u64.. {
            self.step();
            if self.quit {
                break;
            }
            #[cfg(all(target_os = "macos", feature = "syphon"))]
            laterna_io_syphon::pump(0.0);
            let next = k as f64 / fps;
            let now = start.elapsed().as_secs_f64();
            if next > now {
                std::thread::sleep(std::time::Duration::from_secs_f64(next - now));
            }
        }
        Ok(())
    }

    fn open_windows(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let attrs = Window::default_attributes()
            .with_title("Laterna Live — multiview")
            .with_inner_size(LogicalSize::new(960.0, 540.0))
            .with_window_level(if self.on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
        // no title bar: the picture fills the window, which still moves (drag anywhere) and resizes (edges)
        #[cfg(target_os = "macos")]
        let attrs = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attrs
                .with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true)
                .with_titlebar_buttons_hidden(true)
                .with_movable_by_window_background(true)
        };
        let mv_window = el.create_window(attrs).map_err(|e| e.to_string())?;
        let gl = OffscreenGlContext::for_windows(16, 16, crate::window::native_display(&mv_window)?)?;
        let mv_surface = gl.create_window_surface(crate::window::native_window(&mv_window)?, false)?;
        self.init(gl, Some((mv_surface, mv_window)), Some(el))
    }

    /// Opens (first time: creates) or hides an ME's output window. Fullscreen goes to its display.
    fn set_output(&mut self, el: &ActiveEventLoop, i: usize, open: bool, fullscreen: bool) -> Result<(), String> {
        let vsync = self.opts.vsync;
        #[allow(unused_mut)]
        let mut said: Vec<String> = vec![];
        let Some(r) = self.running.as_mut() else { return Ok(()) };
        let Some(b) = r.mes.get_mut(i) else { return Ok(()) };
        if !open {
            if let Some(o) = &mut b.out {
                b.h.send(Cmd::Window(None));
                o.window.set_fullscreen(None);
                o.window.set_visible(false);
                o.visible = false;
                o.surface.set_advice(None);
                #[cfg(target_os = "macos")]
                drop(o.switched.take());
            }
            return Ok(());
        }
        if b.out.is_none() {
            let (w, h) = (b.h.frames.width as f64, b.h.frames.height as f64);
            let m = b.monitor.clone().or_else(|| el.primary_monitor());
            let fit = m.as_ref().map_or(1.0, |m| {
                let s = m.size().to_logical::<f64>(m.scale_factor());
                (s.width * 0.5 / w).min(s.height * 0.5 / h).min(1.0)
            });
            let window = el
                .create_window(Window::default_attributes().with_title(format!("Laterna Live — {} output", b.h.name)).with_inner_size(LogicalSize::new(w * fit, h * fit)))
                .map_err(|e| e.to_string())?;
            let surface = {
                let _turn = r.gl.turn();
                let s = r.gl.create_window_surface(crate::window::native_window(&window)?, vsync)?;
                crate::window::plain_output(&window);
                // the ME thread makes it current with its context
                r.gl.make_current_surfaceless();
                s
            };
            b.out = Some(OutWin { surface: Arc::new(me::OutSurface::new(surface)), window, visible: false, #[cfg(target_os = "macos")] switched: None });
        }
        let o = b.out.as_mut().unwrap();
        o.window.set_visible(true);
        #[cfg(target_os = "macos")]
        if let Some(m) = b.monitor.as_ref().filter(|_| fullscreen) {
            use winit::platform::macos::MonitorHandleExtMacOS;
            let (id, size, fps) = (m.native_id(), crate::display::wanted_size((b.h.frames.width, b.h.frames.height)), b.fps);
            if !self.opts.keep_display_mode && o.switched.is_none() {
                match crate::display::switch(id, size, fps) {
                    Ok(s) => o.switched = s,
                    Err(e) => said.push(format!("{}: {}", b.h.name, e)),
                }
            }
            if let Some(m) = crate::display::current(id) {
                said.push(format!("{}: output display {}{}", b.h.name, m, if o.switched.is_some() { " (switched for the show)" } else { "" }));
            }
        }
        if fullscreen {
            o.window.set_fullscreen(Some(Fullscreen::Borderless(b.monitor.clone())));
        }
        o.window.set_cursor_visible(!fullscreen);
        let size = o.window.inner_size();
        o.surface.set_size(size.width, size.height);
        if !o.visible {
            b.h.send(Cmd::Window(Some(o.surface.clone())));
        }
        o.visible = true;
        for s in said {
            self.say(s);
        }
        Ok(())
    }

    /// Every second: do the fullscreen outputs' displays fit the show? The control page and the log say what is wrong.
    #[cfg(target_os = "macos")]
    fn check_displays(&mut self) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        if Instant::now() < self.next_check {
            return;
        }
        self.next_check = Instant::now() + Duration::from_secs(1);
        let mut said = vec![];
        for b in self.running.iter().flat_map(|r| &r.mes) {
            let Some(o) = b.out.as_ref().filter(|o| o.visible) else { continue };
            let id = o.window.fullscreen().and(o.window.current_monitor()).map(|m| m.native_id());
            let advice = id.and_then(|id| crate::display::check(id, crate::display::wanted_size((b.h.frames.width, b.h.frames.height)), b.fps));
            if o.surface.set_advice(advice.clone()) {
                said.push(format!("{}: output display: {}", b.h.name, advice.unwrap_or("fits the show".into())));
            }
        }
        for s in said {
            self.say(s);
        }
    }

    #[cfg(target_os = "macos")]
    fn display_rate(&mut self, i: usize) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let Some(r) = self.running.as_mut() else { return };
        let b = &mut r.mes[i];
        let fps = b.fps;
        let Some(o) = b.out.as_mut().filter(|o| o.visible) else { return };
        let Some(m) = o.window.current_monitor() else { return };
        let text = match crate::display::set_rate(m.native_id(), fps) {
            Ok(s) => {
                o.switched = Some(match o.switched.take() {
                    Some(old) => s.after(old),
                    None => s,
                });
                format!("{}: output display set to {} fps", b.h.name, fps)
            }
            Err(e) => format!("{}: output display: {}", b.h.name, e),
        };
        self.say(text);
    }
    #[cfg(not(target_os = "macos"))]
    fn display_rate(&mut self, _: usize) {
        self.say("the display's refresh rate is set in the system's settings here");
    }

    /// The show runs at this rate from now on: its internal clock, the MEs without a rate of their own (one with a
    /// DeckLink card keeps the card's), and the displays their outputs are full screen on.
    fn set_show_fps(&mut self, fps: f64) {
        self.opts.fps = fps;
        if let Some((t, stop)) = self.clock_thread.take() {
            stop.store(true, Ordering::Relaxed);
            let _ = t.join();
            if let Some(clock) = self.clock.clone() {
                let stop = Arc::new(AtomicBool::new(false));
                self.clock_thread = Some((clock.run_internal(fps, stop.clone()), stop));
            }
        }
        let mut said = vec![format!("the show runs at {} fps", fps)];
        for b in self.running.iter_mut().flat_map(|r| &mut r.mes).filter(|b| !b.own_fps) {
            b.fps = fps;
            b.h.send(Cmd::Fps(fps));
            #[cfg(target_os = "macos")]
            if let Some(o) = b.out.as_mut().filter(|o| o.visible && !self.opts.keep_display_mode) {
                use winit::platform::macos::MonitorHandleExtMacOS;
                let Some(m) = o.window.fullscreen().and(o.window.current_monitor()) else { continue };
                match crate::display::switch(m.native_id(), crate::display::wanted_size((b.h.frames.width, b.h.frames.height)), fps) {
                    Ok(Some(s)) => {
                        o.switched = Some(match o.switched.take() {
                            Some(old) => s.after(old),
                            None => s,
                        });
                        said.push(format!("{}: output display switched for {} fps", b.h.name, fps));
                    }
                    Ok(None) => {}
                    Err(e) => said.push(format!("{}: output display: {}", b.h.name, e)),
                }
            }
        }
        for s in said {
            self.say(s);
        }
    }

    fn show_rate(&mut self, i: usize) {
        let Some(r) = self.running.as_mut() else { return };
        let hz = r.mes[i].out.as_ref().map_or(0.0f64, |o| o.surface.hz()).round();
        if hz < 1.0 {
            return;
        }
        if self.clock_thread.is_some() {
            return self.say("the show has an internal clock: its frame rate is set on the Outputs page");
        }
        self.opts.fps = hz;
        // an ME with a DeckLink card keeps the card's rate
        for b in &mut r.mes {
            b.fps = hz;
            b.h.send(Cmd::Fps(hz));
        }
        self.say(format!("the show runs at {} fps until it ends (show.json: \"fps\": {})", hz, hz));
    }

    /// A measuring run's next move; it alone switches.
    fn measure_step(&mut self) {
        let Some(m) = self.measure.as_mut() else { return };
        let me = m.me;
        match m.step(&self.owner.handle().snapshot()) {
            measure::Next::Wait => {}
            measure::Next::Command(c) => self.me_command(me, c),
            measure::Next::Say(s) => self.say(s),
            measure::Next::Done => self.quit = true,
        }
    }

    /// The end of a measuring run, also an early one: its table.
    fn measure_report(&mut self) {
        let (Some(mut m), Some(r)) = (self.measure.take(), &self.running) else { return };
        let b = &r.mes[m.me];
        let v = b.h.view.lock().unwrap().clone();
        let _turn = r.gl.turn();
        let window = match &b.out {
            Some(o) if o.visible => format!("output window {}", if o.window.fullscreen().is_some() { "fullscreen" } else { "(not fullscreen)" }),
            _ => "no output window".into(),
        };
        let about = format!("{} {}x{}, {:.1} ms a frame ({:.0}/s), {}, {}", b.h.name, b.h.frames.width, b.h.frames.height, v.pace_ms, 1000.0 / v.pace_ms.max(0.001), window, r.gl.gl.string(gl::RENDERER));
        println!("\n{}", m.report(&about));
    }

    fn me_count(&self) -> usize {
        self.running.as_ref().map_or(0, |r| r.mes.len())
    }

    fn scenes(&self) -> Arc<Vec<laterna_core::catalog::Scene>> {
        self.show.as_ref().map(|s| s.catalog.scenes()).unwrap_or_default()
    }

    /// A command from the page, the controller, the editor or the keys.
    fn command(&mut self, c: Command) {
        match c {
            Command::Me(MeId(me), c) => self.me_command(me, c),
            Command::Values(id, c) => self.values(id, c),
            Command::Outputs(c) => self.outputs_command(c),
            Command::Show(c) => self.show_command(c),
        }
    }

    fn me_command(&mut self, me: usize, c: MeCommand) {
        let Some(r) = &self.running else { return };
        let Some(b) = r.mes.get(me) else { return self.say(format!("no ME {}", me)) };
        match &c {
            MeCommand::Brightness(v) => {
                if let Some(show) = &self.show {
                    show.state.set_brightness(&b.h.name, *v as f64);
                }
            }
            // the keys' cursor follows what is switched
            MeCommand::Cue(id) | MeCommand::Program(id) => {
                if let Some(i) = self.scenes().iter().position(|s| s.id == id.as_str()) {
                    self.cursor[me] = i;
                }
            }
            _ => {}
        }
        b.h.send(Cmd::Me(c));
    }

    /// A scene's control values: kept in the state, sent to its running sources.
    fn values(&mut self, id: SceneId, c: ValueCommand) {
        let Some(show) = &self.show else { return };
        let (controls, id) = (&show.controls, id.as_str());
        match c {
            ValueCommand::Set { name, value } => controls.set_param(id, &name, value),
            ValueCommand::Hue { name, pos } => controls.set_hue(id, &name, pos),
            ValueCommand::Follow { name, follow } => {
                if let Err(e) = controls.set_follow(id, &name, &follow) {
                    self.say(format!("{}: {}", id, e));
                }
            }
            ValueCommand::NextFollow { name } => controls.next_anim(id, &name),
            ValueCommand::StorePreset(k) => controls.store_preset(id, k),
            ValueCommand::RecallPreset(k) => controls.recall_preset(id, k),
            ValueCommand::Reset => controls.reset(id),
            ValueCommand::Randomize => controls.randomize(id),
            ValueCommand::Live { param, value } => {
                // live in the scene's copies on every ME (on air only when saves reload on air too)
                for b in self.running.iter().flat_map(|r| &r.mes) {
                    b.h.send(Cmd::Edit { patch: id.to_string(), param: param.clone(), value: value.clone(), on_air: self.reload_on_air });
                }
            }
        }
    }

    fn outputs_command(&mut self, c: OutputCommand) {
        let n = self.me_count();
        let Some(o) = self.outputs.clone() else { return };
        match c {
            OutputCommand::Route(req, reply) => {
                let answer = |e: String| RouteAnswer { error: Some(e), ..Default::default() };
                if o.setup.running() {
                    return reply.send(answer("the DeckLink setup is running".into()));
                }
                let names: Vec<String> = o.mes.iter().map(|m| m.0.clone()).collect();
                let plan = match outputs::plan(&req, &names, &self.windows, self.displays.len()) {
                    Ok(p) => p,
                    Err(e) => return reply.send(answer(e)),
                };
                self.route(o, req, plan, reply);
            }
            OutputCommand::Identify(asks) => {
                for b in self.running.iter().flat_map(|r| &r.mes) {
                    b.h.send(Cmd::Identify(asks.clone()));
                }
            }
            OutputCommand::Retry(reply) => {
                if o.setup.running() {
                    return reply.send(Err("the DeckLink setup is running".into()));
                }
                // (waits for every ME)
                std::thread::spawn(move || reply.send(me::retry_outputs(&o.mes)));
            }
            OutputCommand::ShowFps(fps) => self.set_show_fps(fps),
            OutputCommand::Window(MeId(i), _) if i >= n => {}
            OutputCommand::Window(MeId(i), w) => match w {
                WindowCommand::Toggle => {
                    let open = self.running.as_ref().and_then(|r| r.mes[i].out.as_ref()).is_some_and(|o| o.visible);
                    self.want_output.push((i, !open, false));
                }
                WindowCommand::Fullscreen => self.want_output.push((i, true, true)),
                WindowCommand::Show { open, display } => self.want_windows.push((i, open, display)),
            },
            OutputCommand::OnTop(on) => {
                self.on_top = on;
                if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
                    w.set_window_level(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
                }
                self.say(if on { "multiview: always on top" } else { "multiview: normal window" });
            }
            OutputCommand::DisplayRate(MeId(i)) if i < n => self.display_rate(i),
            OutputCommand::ShowRate(MeId(i)) if i < n => self.show_rate(i),
            OutputCommand::DisplayRate(_) | OutputCommand::ShowRate(_) => {}
            OutputCommand::Setup(req, reply) => {
                // (an answer to the wizard waits for its next question)
                std::thread::spawn(move || reply.send(decklink_wizard::request(&o, req)));
            }
        }
    }

    /// A routing from the Outputs page: the windows as planned at once (what the page asks for next), applied on a
    /// thread of its own (it waits for every ME), then the windows opened or closed and the frame rate set.
    fn route(&mut self, o: Arc<outputs::Outputs>, req: RouteRequest, plan: outputs::Plan, reply: laterna_core::command::Reply<RouteAnswer>) {
        let before = self.windows.clone();
        if let Some(w) = &plan.windows {
            self.windows = w.clone();
        }
        let show = self.owner.handle();
        std::thread::spawn(move || {
            let mut answer = outputs::put_routes(&o, &plan.routes, &plan.configs);
            if answer.error.is_none() || answer.partly {
                for (i, w) in plan.windows.iter().flatten().enumerate() {
                    if (w.open, w.display) != (before[i].open, before[i].display) {
                        show.send(Command::Outputs(OutputCommand::Window(MeId(i), WindowCommand::Show { open: w.open, display: w.display.filter(|_| w.has) })));
                    }
                }
                if let Some(fps) = req.fps {
                    show.send(Command::Outputs(OutputCommand::ShowFps(fps)));
                    if let Err(e) = outputs::save_fps(&o, fps) {
                        answer = RouteAnswer { error: Some(e), partly: true, saved: false };
                    }
                }
            }
            reply.send(answer);
        });
    }

    fn show_command(&mut self, c: ShowCommand) {
        let Some(show) = self.show.clone() else { return };
        match c {
            ShowCommand::Rescan => {
                let scenes = show.catalog.scenes();
                let at: Vec<Option<String>> = self.cursor.iter().map(|&i| scenes.get(i).map(|s| s.id.clone())).collect();
                match show.catalog.rescan() {
                    Ok(n) => {
                        let now = show.catalog.scenes();
                        // the cursors stay on their scenes
                        for (c, id) in self.cursor.iter_mut().zip(at) {
                            *c = id.and_then(|id| now.iter().position(|s| s.id == id)).unwrap_or(0);
                        }
                        self.say(format!("rescan: {} scenes", n));
                    }
                    Err(e) => self.say(format!("rescan: {}", e)),
                }
            }
            ShowCommand::SceneSaved(id) => self.route_saved(id.as_str()),
            ShowCommand::Layout(l) => show.state.set_layout(l),
            ShowCommand::Beat(b) => show.controls.beat(b),
            ShowCommand::Select(id) => show.state.set_sel(id.map(|i| i.0)),
            ShowCommand::ActiveMe(MeId(i)) => {
                if let Some(b) = self.running.as_ref().and_then(|r| r.mes.get(i)) {
                    self.active = i;
                    self.say(format!("active ME: {}", b.h.name));
                }
            }
            ShowCommand::Layer(MeId(i), n) => {
                if let Some(b) = self.running.as_ref().and_then(|r| r.mes.get(i)) {
                    show.state.set_layer(&b.h.name, n);
                }
            }
            ShowCommand::ReloadOnAir(on) => {
                self.reload_on_air = on;
                self.say(if on { "saving in the editor reloads the patch on air too" } else { "saving in the editor reloads the patch on preview only" });
            }
            ShowCommand::Mes(mes, reply) => {
                let r = self.outputs.as_ref().map_or(Err("starting".into()), |o| outputs::save_mes(o, &show.state, &mes));
                self.restart |= r.is_ok();
                reply.send(r);
            }
            ShowCommand::Controller(c) => self.controller = c,
        }
    }

    /// A key in the windows or a --demo script.
    fn key(&mut self, k: KeyAction) {
        let n = self.me_count();
        if n == 0 {
            return;
        }
        if k != KeyAction::Quit {
            self.quit_armed = None;
        }
        let me = self.active.min(n - 1);
        let scenes = self.scenes();
        let nth = |i: usize| scenes.get(i).map(|s| SceneId(s.id.clone()));
        let c = match k {
            KeyAction::Me(c) => Command::Me(MeId(me), c),
            KeyAction::CueNth(i) => match nth(i) {
                Some(id) => Command::Me(MeId(me), MeCommand::Cue(id)),
                None => return,
            },
            KeyAction::ProgramNth(i) => match nth(i) {
                Some(id) => Command::Me(MeId(me), MeCommand::Program(id)),
                None => return,
            },
            KeyAction::KeySourceNth(k, i) => match nth(i) {
                Some(id) => Command::Me(MeId(me), MeCommand::Key(k, KeyCommand::Source(id))),
                None => return,
            },
            KeyAction::Cue => match nth(self.cursor[me]) {
                Some(id) => Command::Me(MeId(me), MeCommand::Cue(id)),
                None => return,
            },
            KeyAction::Up | KeyAction::Down => {
                let len = scenes.len().max(1);
                let c = &mut self.cursor[me];
                *c = if k == KeyAction::Up { (*c + len - 1) % len } else { (*c + 1) % len };
                return;
            }
            KeyAction::NextMe => Command::Show(ShowCommand::ActiveMe(MeId((me + 1) % n))),
            KeyAction::Rescan => Command::Show(ShowCommand::Rescan),
            KeyAction::Window(at, w) => Command::Outputs(OutputCommand::Window(MeId(at.unwrap_or(me)), w)),
            KeyAction::OnTop => Command::Outputs(OutputCommand::OnTop(!self.on_top)),
            KeyAction::Edit => return self.edit(me),
            KeyAction::Capture => {
                self.snap_pending = true;
                return;
            }
            KeyAction::Restart => {
                self.restart = true;
                return;
            }
            KeyAction::Quit => {
                if self.quit_armed.is_some_and(|t| t.elapsed().as_secs_f64() < 2.0) {
                    self.quit = true;
                } else {
                    self.quit_armed = Some(Instant::now());
                    self.say("press Q again to quit");
                }
                return;
            }
        };
        self.command(c);
    }

    /// Opens the editor for the scene under ME `i`'s cursor in the browser on this machine.
    fn edit(&self, i: usize) {
        let Some((base, pin)) = &self.local_web else { return self.say("editor: the web page is off") };
        let Some(e) = self.scenes().get(self.cursor[i]).cloned() else { return };
        let url = format!("{}/edit/{}?pin={}", base, e.id.replace(' ', "%20"), pin);
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        match std::process::Command::new(opener).arg(&url).spawn() {
            Ok(_) => self.say(format!("editor: {}", url)),
            Err(e) => self.say(format!("{} {}: {}", opener, url, e)),
        }
    }

    /// A saved patch (its path below the editor root: the scene id) goes to every ME.
    fn route_saved(&self, id: &str) {
        let Some(r) = &self.running else { return };
        for b in &r.mes {
            b.h.send(Cmd::Saved(if self.reload_on_air { format!("pgm:{}", id) } else { id.to_string() }));
        }
    }

    fn snap(&mut self) {
        let Some(dir) = self.opts.snap_dir.clone() else { return self.say("snap: no --snap <dir>") };
        let _ = std::fs::create_dir_all(&dir);
        let Some(r) = &self.running else { return };
        let (mw, mh) = r.mv_size;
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
        match std::fs::write(&file, laterna_base_media::png::encode_rgba(mw as u32, mh as u32, &flipped)) {
            Ok(()) => self.say(format!("snap: {}", file.display())),
            Err(e) => self.say(format!("{}: {}", file.display(), e)),
        }
    }

    /// The snapshot of everything as it is now, for the page, the controller, the editor and a measuring run.
    fn publish(&mut self) {
        self.published = Instant::now();
        let (Some(show), Some(r)) = (&self.show, &self.running) else { return };
        let scenes = show.catalog.scenes();
        let per_frame = show.state.per_frame();
        let groups = show.catalog.groups();
        let info = scenes
            .iter()
            .map(|e| SceneInfo {
                kind: source_thread::Kind::of(&e.file).name(),
                params: show.controls.param_defs(&e.id),
                params_known: show.controls.params_known(&e.id),
                follow_values: show.controls.follow_values(&e.id),
                hues: show.controls.hues(&e.id),
                restart: per_frame.restart(e, groups),
                note: show.sources.note(&e.id),
                cost: show.costs.get(&e.id),
            })
            .collect();
        let state = show.state.shared();
        let mes = r
            .mes
            .iter()
            .enumerate()
            .map(|(i, b)| MeSnapshot {
                name: b.h.name.clone(),
                size: (b.h.frames.width, b.h.frames.height),
                view: b.h.view.lock().unwrap().clone(),
                layer: show.state.layer(&b.h.name),
                window: self.windows.get(i).copied(),
            })
            .collect();
        let log = self.log.lock().unwrap();
        let o = self.outputs.as_ref();
        self.owner.publish(Snapshot {
            mes,
            active: self.active,
            groups: groups.to_vec(),
            info,
            per_frame,
            beat: show.beat.view(),
            log: log.iter().skip(log.len().saturating_sub(40)).cloned().collect(),
            reload_on_air: self.reload_on_air,
            on_top: self.on_top,
            multiview: !self.opts.no_window,
            outputs: OutputsView {
                routes: o.map(|o| o.routes.lock().unwrap().clone()).unwrap_or_default(),
                displays: self.displays.clone(),
                fps: self.opts.fps,
                show_mes: self.show_mes.clone(),
                setup: o.filter(|o| o.wizard.is_some()).map(|o| SetupView { running: o.setup.running(), off_air: o.setup.off_air() }),
            },
            controller: self.controller.clone(),
            scenes,
            state,
        });
    }

    /// One UI frame: commands, keys, the MEs' newest frames into the multiview and the output windows.
    fn step(&mut self) {
        if self.running.is_none() {
            return;
        }
        self.mark.fetch_add(0x100, Ordering::Relaxed);
        if self.restart {
            me_config::again();
            self.quit = true;
            return;
        }
        let now = self.started.elapsed().as_secs_f64();
        if self.opts.seconds.is_some_and(|s| now >= s) || crate::stop::asked() {
            self.quit = true;
            return;
        }
        let commands: Vec<Command> = self.owner.commands().collect();
        let asked = !commands.is_empty();
        for c in commands {
            // a measuring run alone switches
            if self.measure.is_some() && matches!(c, Command::Me(..)) {
                continue;
            }
            self.command(c);
        }
        for k in std::mem::take(&mut self.pending) {
            self.key(k);
        }
        self.measure_step();
        // values changed without the page (a brightness from the script or a controller) are kept too
        if let Some(show) = &self.show {
            for b in self.running.iter().flat_map(|r| &r.mes) {
                let on = b.h.view.lock().unwrap().on();
                if let Some(on) = on {
                    show.state.set_last_on(&b.h.name, on);
                }
            }
        }
        // shader folders reload like a save in the editor
        for id in self.show.as_ref().map(|show| show.changed_shaders()).unwrap_or_default() {
            self.route_saved(&id);
        }
        let mut snap = std::mem::take(&mut self.snap_pending);
        while self.script.first().is_some_and(|(t, _)| *t <= now) {
            let (_, k) = self.script.remove(0);
            match k.as_str() {
                "snap" => snap = true, // after this frame's multiview
                k => {
                    if let Some(a) = script_key(k) {
                        self.key(a);
                    }
                }
            }
        }
        if asked || self.published.elapsed() >= PUBLISH {
            self.publish();
        }
        let mut stopped = None;
        let mut down = None;
        let guard = self.running.as_ref().unwrap().gl.turn();
        let active = self.active;
        let faders = Some(&self.controller).filter(|c| c.device.is_some()).map_or(vec![], |c| c.faders.clone());
        let r = self.running.as_mut().unwrap();
        let g = &r.gl.gl;

        // the newest frame of every ME (held until the end of this frame)
        for b in r.mes.iter_mut() {
            b.cur = b.h.frames.slots.acquire(g, 0).map(|(slot, has_pvw)| {
                // GL makes another context's writes to a shared texture visible once it is attached again here
                let (pgm_t, pvw_t) = b.h.frames.textures[slot];
                unsafe {
                    for (fbo, tex) in [(b.read[slot].0, pgm_t), (b.read[slot].1, pvw_t)] {
                        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
                        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
                    }
                }
                (b.read[slot].0, has_pvw.then_some(b.read[slot].1))
            });
            let v = b.h.view.lock().unwrap();
            if let Some(e) = &v.error {
                stopped = Some(format!("ME {}: {}", b.h.name, e));
            }
            if let Some((r, e)) = v.down.first() {
                down = Some(format!("ME {}: {}: {}", b.h.name, route::describe(r), e));
            }
        }

        // multiview: a row per ME, PVW left (green tally, red while it dissolves on air), PGM right (red)
        let (mw, mh) = r.mv_size;
        unsafe {
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.Viewport)(0, 0, mw, mh);
            (g.Enable)(gl::SCISSOR_TEST);
            let rect = |x: i32, y: i32, ww: i32, hh: i32, c: [f32; 3]| {
                (g.Scissor)(x, y, ww, hh);
                (g.ClearColor)(c[0], c[1], c[2], 1.0);
                (g.Clear)(gl::COLOR_BUFFER_BIT);
            };
            let mut top = mh;
            let mut tiles = vec![];
            let mut labels = vec![];
            for (i, b) in r.mes.iter().enumerate() {
                let th = tile_h(b.h.frames.width, b.h.frames.height);
                let (w, h) = (b.h.frames.tex_w, b.h.frames.tex_h);
                let y = top - th;
                top = y;
                let (auto, has_pvw, reloaded, brightness) = {
                    let v = b.h.view.lock().unwrap();
                    (v.mix.is_some(), v.pvw.is_some(), v.reloaded.is_some_and(|t| t.elapsed().as_secs_f64() < RELOADED_SECS), v.brightness)
                };
                bright_bar(&rect, brightness, faders.get(8).filter(|_| i == active).and_then(FaderView::waits), STRIPE + 2 * TILE_W, y, th);
                if reloaded && has_pvw {
                    labels.push((STRIPE + 3 + 6, y + th - 3 - 6));
                }
                let bw = 3;
                rect(0, y, STRIPE, th, if i == active && r.mes.len() > 1 { [0.95, 0.8, 0.1] } else { [0.08, 0.08, 0.08] });
                let pvw_tally = if auto { [0.85, 0.1, 0.1] } else if has_pvw { [0.1, 0.75, 0.2] } else { [0.25, 0.25, 0.25] };
                rect(STRIPE, y, TILE_W, th, pvw_tally);
                rect(STRIPE + TILE_W, y, TILE_W, th, [0.85, 0.1, 0.1]);
                rect(STRIPE + bw, y + bw, TILE_W - 2 * bw, th - 2 * bw, [0.0, 0.0, 0.0]);
                rect(STRIPE + TILE_W + bw, y + bw, TILE_W - 2 * bw, th - 2 * bw, [0.0, 0.0, 0.0]);
                if let Some((pgm, pvw)) = b.cur {
                    if let Some(pvw) = pvw {
                        tiles.push((pvw, w, h, STRIPE + bw, y + bw, STRIPE + TILE_W - bw, y + th - bw));
                    }
                    tiles.push((pgm, w, h, STRIPE + TILE_W + bw, y + bw, STRIPE + 2 * TILE_W - bw, y + th - bw));
                }
            }
            (g.Disable)(gl::SCISSOR_TEST);
            (g.BindFramebuffer)(gl::DRAW_FRAMEBUFFER, r.multiview.fbo);
            for (src, w, h, x0, y0, x1, y1) in tiles {
                (g.BindFramebuffer)(gl::READ_FRAMEBUFFER, src);
                (g.BlitFramebuffer)(0, 0, w, h, x0, y0, x1, y1, gl::COLOR_BUFFER_BIT, gl::LINEAR as u32);
            }
            // RELOADED on a PVW a save just reloaded (top left of the tile)
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.Enable)(gl::SCISSOR_TEST);
            if let Some(show) = &self.show {
                beat_panel(&rect, &show.beat, mw);
                fader_panel(&rect, &faders);
            }
            for (x, top) in labels {
                pixel_text(&rect, "RELOADED", x, top, 3, [0.1, 0.45, 0.95], [1.0, 1.0, 1.0]);
            }
            (g.Disable)(gl::SCISSOR_TEST);
            // the multiview is opaque: transparent program parts (keys, FTB) show as black
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.multiview.fbo);
            (g.ColorMask)(0, 0, 0, 1);
            (g.ClearColor)(0.0, 0.0, 0.0, 1.0);
            (g.Clear)(gl::COLOR_BUFFER_BIT);
            (g.ColorMask)(1, 1, 1, 1);
            (g.BindFramebuffer)(gl::FRAMEBUFFER, r.gl.fbo);
        }

        // the output windows are presented by their MEs (their size from here); the multiview here
        for b in &r.mes {
            if let Some(o) = b.out.as_ref().filter(|o| o.visible) {
                let size = o.window.inner_size();
                o.surface.set_size(size.width, size.height);
                #[cfg(target_os = "macos")]
                if let Some(m) = o.window.current_monitor() {
                    use winit::platform::macos::MonitorHandleExtMacOS;
                    o.surface.set_display(m.native_id());
                }
                o.surface.set_refresh(o.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).unwrap_or(0));
            }
        }
        let mut res = Ok(());
        let shown = self.mv_down.is_none_or(|again| Instant::now() >= again);
        if let Some((surface, window)) = r.mv_window.as_ref().filter(|_| shown) {
            let size = window.inner_size();
            res = r.gl.present_from(surface, size.width as i32, size.height as i32, r.multiview.fbo, mw, mh, Some(0));
            if res.is_err() {
                r.gl.make_current_surfaceless();
            }
        }
        if snap {
            self.snap();
        }
        let r = self.running.as_mut().unwrap();
        // the MEs may write these slots again once the reads are done (a fence their GPUs wait for)
        for b in r.mes.iter_mut() {
            if b.cur.take().is_some() {
                b.h.frames.slots.release(&r.gl.gl, 0);
            }
        }
        drop(guard);
        // the multiview shows the show, it is not the show: the MEs go on, its window is tried again every second
        match res {
            Ok(()) if shown => {
                if self.mv_down.take().is_some() {
                    self.say("multiview: back");
                }
            }
            Ok(()) => {}
            Err(e) => {
                if self.mv_down.is_none() {
                    self.say(format!("multiview: {} (the MEs go on)", e));
                }
                self.mv_down = Some(Instant::now() + Duration::from_secs(1));
                down.get_or_insert(format!("multiview: {}", e));
            }
        }
        if let (Some(e), true) = (stopped, self.opts.no_window) {
            // a test run (no windows) fails when an ME stops; with windows the operator sees it and goes on
            self.error = Some(e);
            self.quit = true;
        } else if self.opts.seconds.is_some() && self.error.is_none() {
            // a test run goes on without a failed output, and fails at its end
            self.error = down;
        }
    }

    /// Lets go of everything, the outputs above all; a second call does nothing.
    fn close(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        self.watchdog = None;
        // (the controller goes dark)
        self.apc = None;
        self.measure_report();
        // a stuck patch can hold the GL turn all of this waits for
        let _ = std::thread::Builder::new().name("quit".into()).spawn(|| {
            std::thread::sleep(QUIT_WAIT);
            eprintln!("quit: something hangs, ending anyway");
            me_config::start_again_if_asked();
            std::process::exit(1);
        });
        if let Some(show) = &self.show {
            show.state.flush();
        }
        if let Some(r) = self.running.take() {
            let guard = r.gl.turn();
            let g = &r.gl.gl;
            for b in &r.mes {
                for (a, c) in &b.read {
                    unsafe { (g.DeleteFramebuffers)(2, [*a, *c].as_ptr()) };
                }
            }
            r.multiview.delete(g);
            drop(guard);
            // dropping the ME handles ends their threads (outputs closed, GL objects freed)
            self.say("quitting: closing the outputs");
            drop(r);
            self.say("outputs closed");
        }
        if let Some((t, stop)) = self.clock_thread.take() {
            stop.store(true, Ordering::Relaxed);
            let _ = t.join();
        }
    }
}


/// How long quitting may take before the process ends anyway (longer than the sources' own wait).
const QUIT_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// The multiview tile height for a w × h ME.
fn tile_h(w: i32, h: i32) -> i32 {
    ((TILE_W as i64 * h as i64) / w.max(1) as i64) as i32
}

/// The multiview's frame rate (the UI thread's pace; the outputs run at their MEs').
const MULTIVIEW_FPS: f64 = 60.0;

/// How long the multiview shows RELOADED on a preview.
const RELOADED_SECS: f64 = 3.0;

/// Text in a 5×7 pixel font of rects (scale: pixel size), on a box; `top` is the top edge (GL y up).
fn pixel_text(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), text: &str, x: i32, top: i32, scale: i32, bg: [f32; 3], fg: [f32; 3]) {
    let pad = 2 * scale;
    let n = text.chars().count() as i32;
    rect(x, top - 7 * scale - 2 * pad, n * 6 * scale - scale + 2 * pad, 7 * scale + 2 * pad, bg);
    for (k, c) in text.chars().enumerate() {
        let rows: [u8; 7] = match c {
            'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
            'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
            'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
            'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
            'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
            'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
            'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
            'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
            'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
            '-' => [0, 0, 0, 0b11111, 0, 0, 0],
            '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
            '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
            '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
            '3' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
            '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
            '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
            '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
            '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
            '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
            '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
            _ => [0; 7],
        };
        let gx = x + pad + k as i32 * 6 * scale;
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    rect(gx + col * scale, top - pad - (row as i32 + 1) * scale, scale, scale, fg);
                }
            }
        }
    }
}

/// How bright an ME's outputs are, right of its program (the pictures here are not darkened): a bar and per cent,
/// yellow below full.
fn bright_bar(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), brightness: f64, fader: Option<f64>, x: i32, y: i32, h: i32) {
    rect(x, y, BRIGHT_W, h, [0.0; 3]);
    let c = if brightness < 0.995 { [0.95, 0.8, 0.1] } else { [0.45, 0.45, 0.45] };
    let (bottom, full) = (y + 24, h - 24 - 6);
    rect(x + 16, bottom, 12, full, [0.16, 0.16, 0.16]);
    let lit = (brightness * full as f64).round() as i32;
    if lit > 0 {
        rect(x + 16, bottom, 12, lit, c);
    }
    // the controller's fader, until it has the value
    if let Some(hw) = fader {
        rect(x + 8, bottom + (hw * (full - 2) as f64) as i32, 28, 2, [0.95, 0.8, 0.1]);
    }
    let text = format!("{:.0}", brightness * 100.0);
    // 12 px a digit and 8 around them
    let w = text.len() as i32 * 12 + 6;
    pixel_text(rect, &text, x + (BRIGHT_W - w) / 2, y + 22, 2, [0.0; 3], c);
}

/// The controller's faders 1 to 8 under the preview, where they move something: the value, and a yellow mark where the fader
/// is until it has the value.
fn fader_panel(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), faders: &[FaderView]) {
    let (w, y) = (TILE_W / 8, 16);
    for (k, f) in faders.iter().take(8).enumerate().filter(|(_, f)| !f.label.is_empty()) {
        let (x, long) = (STRIPE + k as i32 * w + 4, w - 12);
        rect(x, y, long, 4, [0.16, 0.16, 0.16]);
        let v = (f.value * long as f64) as i32;
        if v > 0 {
            rect(x, y, v, 4, if f.caught { [0.3, 0.5, 0.85] } else { [0.35, 0.35, 0.35] });
        }
        if let Some(hw) = f.waits() {
            rect(x + (hw * (long - 2) as f64) as i32, y - 6, 2, 16, [0.95, 0.8, 0.1]);
        }
    }
}

/// The tempo, the beat of the bar and the levels, in the line under the multiview's pictures (once there is any).
fn beat_panel(rect: &dyn Fn(i32, i32, i32, i32, [f32; 3]), beat: &beat::Beat, mw: i32) {
    rect(0, 0, mw, BEAT_H, [0.0; 3]);
    if !beat.on() {
        return;
    }
    let now = beat.now(beat.time());
    let (y, h) = (9, 18);
    let mut x = mw - 300;
    let text = if now.beat.is_some() { format!("{:>3.0} BPM", now.bpm) } else { "--- BPM".into() };
    pixel_text(rect, &text, x, y + h + 4, 2, [0.0; 3], [1.0, 1.0, 1.0]);
    x += 100;
    for k in 0..4 {
        let lit = now.beat.is_some_and(|b| b.rem_euclid(4.0) as i32 == k && b.rem_euclid(1.0) < 0.6);
        let c = if !lit { [0.2, 0.2, 0.2] } else if k == 0 { [0.95, 0.3, 0.2] } else { [0.95, 0.8, 0.1] };
        rect(x + k * 28, y, 24, h, c);
    }
    x += 4 * 28 + 10;
    for (k, l) in now.levels.iter().take(3).enumerate() {
        let x = x + k as i32 * 24;
        rect(x, y, 20, h, [0.16, 0.16, 0.16]);
        let l = (l * h as f32) as i32;
        if l > 0 {
            rect(x, y, 20, l, [0.2, 0.75, 0.35]);
        }
    }
}

fn wrap_texture(g: &gl::Gl, tex: GLuint) -> Result<GLuint, String> {
    unsafe {
        let mut fbo = 0;
        (g.GenFramebuffers)(1, &mut fbo);
        (g.BindFramebuffer)(gl::FRAMEBUFFER, fbo);
        (g.FramebufferTexture2D)(gl::FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
        let ok = (g.CheckFramebufferStatus)(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE;
        (g.BindFramebuffer)(gl::FRAMEBUFFER, 0);
        if ok {
            Ok(fbo)
        } else {
            Err("an ME frame texture is not usable in the UI context (no shared textures?)".into())
        }
    }
}

impl ApplicationHandler for Shell {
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
        let Some(r) = self.running.as_ref() else { return };
        let mv_id = r.mv_window.as_ref().map(|w| w.1.id());
        let out_me = r.mes.iter().position(|b| b.out.as_ref().is_some_and(|o| o.window.id() == id));
        match event {
            // closing an output window hides it; closing the multiview is a quit request like Q
            WindowEvent::CloseRequested if out_me.is_some() => self.want_output.push((out_me.unwrap(), false, false)),
            WindowEvent::CloseRequested => self.pending.push(KeyAction::Quit),
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(o) = out_me.and_then(|i| r.mes[i].out.as_ref()) {
                    crate::window::plain_output(&o.window);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.ctrl = m.state().control_key() || m.state().super_key(),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => {
                if let Some(a) = window_key(&logical_key, self.ctrl) {
                    // O / F in an output window act on that window's ME
                    self.pending.push(match a {
                        KeyAction::Window(None, w) => KeyAction::Window(out_me, w),
                        a => a,
                    });
                }
            }
            WindowEvent::RedrawRequested if Some(id) == mv_id => {
                self.step();
                if self.quit {
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let wanted = std::mem::take(&mut self.want_windows);
        for (i, open, display) in wanted {
            let Some(b) = self.running.as_mut().and_then(|r| r.mes.get_mut(i)) else { continue };
            if let Some(m) = display.and_then(|d| el.available_monitors().nth(d)) {
                // to another display: closed first (that one gets its mode back)
                if b.monitor.as_ref() != Some(&m) && b.out.as_ref().is_some_and(|o| o.visible) {
                    self.want_output.push((i, false, false));
                }
                (b.monitor, b.full) = (Some(m), true);
            }
            self.want_output.push((i, open, b.full));
        }
        if Instant::now() >= self.next_displays {
            self.next_displays = Instant::now() + std::time::Duration::from_secs(1);
            let main = el.primary_monitor();
            self.displays = el
                .available_monitors()
                .enumerate()
                .map(|(k, m)| {
                    let (name, s) = (m.name().unwrap_or(format!("display {}", k)), m.size());
                    format!("{} {}×{}{}", name, s.width, s.height, if main.as_ref() == Some(&m) { " (main display)" } else { "" })
                })
                .collect();
        }
        for (i, open, full) in std::mem::take(&mut self.want_output) {
            let name = self.running.as_ref().and_then(|r| r.mes.get(i)).map(|b| b.h.name.clone()).unwrap_or_default();
            match self.set_output(el, i, open, full) {
                Ok(()) => self.say(format!("{}: output window {}", name, if open { "open" } else { "hidden" })),
                Err(e) => self.say(format!("{}: output window: {}", name, e)),
            }
            let is = self.running.as_ref().and_then(|r| r.mes.get(i)).and_then(|b| b.out.as_ref()).is_some_and(|o| o.visible);
            if let Some(w) = self.windows.get_mut(i) {
                w.open = is;
                w.has |= is;
            }
        }
        #[cfg(target_os = "macos")]
        self.check_displays();
        if crate::stop::asked() {
            el.exit();
        }
        if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
            let now = Instant::now();
            if now >= self.next_mv {
                w.request_redraw();
                let period = std::time::Duration::from_secs_f64(1.0 / MULTIVIEW_FPS);
                self.next_mv += period;
                if self.next_mv < now {
                    self.next_mv = now + period;
                }
            }
            el.set_control_flow(ControlFlow::WaitUntil(self.next_mv));
        }
    }

    /// (after Cmd+Q the process ends without coming back from the event loop: the outputs are closed here)
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        self.close();
    }
}

/// `ctrl`: Ctrl (or Cmd) held, Ctrl+digit is the PGM row
fn window_key(k: &Key, ctrl: bool) -> Option<KeyAction> {
    Some(match k.as_ref() {
        Key::Named(NamedKey::ArrowUp) => KeyAction::Up,
        Key::Named(NamedKey::ArrowDown) => KeyAction::Down,
        Key::Named(NamedKey::Enter) => KeyAction::Cue,
        Key::Named(NamedKey::Space) => KeyAction::Me(MeCommand::Auto),
        Key::Named(NamedKey::Tab) => KeyAction::NextMe,
        Key::Character(c) => {
            let c = c.chars().next()?;
            return match (ctrl, c) {
                (true, d @ '1'..='9') => Some(KeyAction::ProgramNth(d as usize - '1' as usize)),
                (true, _) => None,
                (false, c) => char_key(c),
            };
        }
        _ => return None,
    })
}

/// A key in a --demo script: space, enter, up, down, tab, ctrl+1..9, key1-src-4 …, bright-50, restart, or the key's
/// character.
fn script_key(k: &str) -> Option<KeyAction> {
    match k {
        "space" => Some(KeyAction::Me(MeCommand::Auto)),
        "enter" => Some(KeyAction::Cue),
        "up" => Some(KeyAction::Up),
        "down" => Some(KeyAction::Down),
        "tab" => Some(KeyAction::NextMe),
        "restart" => Some(KeyAction::Restart),
        k if k.starts_with("ctrl+") => k[5..].parse::<usize>().ok().filter(|d| (1..=9).contains(d)).map(|d| KeyAction::ProgramNth(d - 1)),
        k if k.starts_with("key") || k.starts_with("dsk") => key_word(k),
        k if k.starts_with("bright-") => k[7..].parse::<f32>().ok().filter(|p| (0.0..=100.0).contains(p)).map(|p| KeyAction::Me(MeCommand::Brightness(p / 100.0))),
        k => k.chars().next().and_then(char_key),
    }
}

/// A downstream key in a --demo script: key1-src-4 (patch 4 as key 1's source), key1-cut, key1-auto, key2-tie ("dsk1-…" also).
fn key_word(w: &str) -> Option<KeyAction> {
    let mut p = w.strip_prefix("key").or(w.strip_prefix("dsk"))?.split('-');
    let k = p.next()?.parse::<usize>().ok().filter(|k| *k >= 1)? - 1;
    let c = match (p.next()?, p.next()) {
        ("src", Some(i)) => return Some(KeyAction::KeySourceNth(k, i.parse::<usize>().ok().filter(|i| *i >= 1)? - 1)),
        ("cut", None) => KeyCommand::Cut,
        ("auto", None) => KeyCommand::Auto,
        ("tie", None) => KeyCommand::Tie,
        _ => return None,
    };
    Some(KeyAction::Me(MeCommand::Key(k, c)))
}

fn char_key(c: char) -> Option<KeyAction> {
    let me = |c| Some(KeyAction::Me(c));
    match c.to_ascii_lowercase() {
        ' ' => me(MeCommand::Auto),
        'c' => me(MeCommand::Cut),
        'b' => me(MeCommand::Ftb),
        '+' | '=' => me(MeCommand::RateUp),
        '-' | '_' => me(MeCommand::RateDown),
        'd' => me(MeCommand::Automix(None)),
        's' => Some(KeyAction::Rescan),
        'f' => Some(KeyAction::Window(None, WindowCommand::Fullscreen)),
        'o' => Some(KeyAction::Window(None, WindowCommand::Toggle)),
        'p' => Some(KeyAction::Capture),
        't' => Some(KeyAction::OnTop),
        'q' => Some(KeyAction::Quit),
        'e' => Some(KeyAction::Edit),
        'k' => Some(KeyAction::Up),
        'j' => Some(KeyAction::Down),
        d @ '1'..='9' => Some(KeyAction::CueNth(d as usize - '1' as usize)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_is_parsed_and_sorted() {
        let s = parse_script("2:snap 0.5:2  1:space").unwrap();
        assert_eq!(s, vec![(0.5, "2".to_string()), (1.0, "space".to_string()), (2.0, "snap".to_string())]);
        assert!(parse_script("1-space").is_err());
        assert!(parse_script("x:space").is_err());
    }

    #[test]
    fn script_keys() {
        assert_eq!(key_word("key1-src-4"), Some(KeyAction::KeySourceNth(0, 3)));
        assert_eq!(key_word("key2-auto"), Some(KeyAction::Me(MeCommand::Key(1, KeyCommand::Auto))));
        assert_eq!(key_word("key1-tie"), Some(KeyAction::Me(MeCommand::Key(0, KeyCommand::Tie))));
        assert_eq!(key_word("key0-cut"), None);
        assert_eq!(key_word("key1-src-0"), None);
        assert_eq!(key_word("dsk1-cut-2"), None);
        assert_eq!(script_key("ctrl+3"), Some(KeyAction::ProgramNth(2)));
        assert_eq!(script_key("bright-50"), Some(KeyAction::Me(MeCommand::Brightness(0.5))));
        assert_eq!(script_key("2"), Some(KeyAction::CueNth(1)));
        assert_eq!(script_key("o"), Some(KeyAction::Window(None, WindowCommand::Toggle)));
    }
}
