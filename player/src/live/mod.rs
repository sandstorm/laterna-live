//! `live`: a vision mixer for patches, operated like a Blackmagic ATEM, with one or more MEs.
//!
//! The scenes are one catalog for the whole show (laterna-core's `show`): groups, each a folder of scenes (its subfolders holding
//! a `patch.json`, an ISF or Shadertoy file). An ME takes any of them, with its own PGM (on air) and PVW (cued), key layers, its own
//! outputs and its own render thread (laterna-core's `me`): e.g. the LED wall over HDMI and the overlays (fill + key) over
//! DeckLink. The show clock keeps the MEs in step; a patch used by two MEs of the same size renders
//! once. `--folder` makes one ME on one group; `--show <dir>` reads `<dir>/show.json` (main.rs).
//! CUT swaps PGM and PVW at once, AUTO dissolves PVW over PGM at the transition rate and then swaps them (the old
//! program sits in PVW afterwards, as on an ATEM), FTB fades the program to black (and its key to transparent).
//!
//! Everything that operates the switcher (the web page, the APC controller, the editor, a measuring run) sends
//! `Command`s and reads the `Snapshot` the shell (shell.rs) publishes; the shell alone carries
//! them out. The operator's screen is a web page (laterna-control-web): the switcher prints its address with the PIN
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
//! Automix (`--demo` starts with it): an ME runs itself on the beat (laterna-core's `me::automix`). The operator's own cues and takes go on as
//! usual: what they cue is next, what they take stays its time.
//! `--demo "<script>"` plays a fixed script instead, once: "0.5:2 1:space 2.2:snap 3:b 4:tab" presses those keys
//! at those seconds (names: space, enter, up, down, tab, ctrl+1..9, dsk1-auto …, bright-50 (the ME at 50 %), or the
//! key's character; `snap` writes the
//! multiview to `--snap <dir>`/snap_N.png). `--seconds` quits after that long. Together with `--no-window` this
//! is the switcher's test.
//!
//! Every patch renders on its own thread (laterna-core's `source`): loading one never stalls a program; each ME presents its
//! outputs, its output window included, from its own thread.

pub mod decklink_wizard;
mod displays;
pub mod measure;
pub mod me_config;
mod multiview;
mod outputs;
mod shell;
mod thumbnails;
mod watchdog;

use multiview::{Running, UiMe};
use displays::OutWin;
use shell::KeyAction;

pub use laterna_core::{beat, clock, me, route, show};

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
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
use laterna_core::output::OutputFactory;
use me::{Cmd, MeHandle, MeSettings, MeSpec, TILE_W};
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
    pub make_outputs: Arc<dyn OutputFactory>,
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

/// The switcher on the UI thread: starts the MEs, the clock, the web page and the APC, runs the multiview and the
/// output windows (winit's application), carries out the commands and publishes the snapshot.
struct Shell {
    opts: Options,
    show: Option<show::Show>,
    /// the internal show clock, if that is what drives the show, its thread and its stop flag
    clock: Option<Arc<clock::Clock>>,
    clock_thread: Option<ClockThread>,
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
    /// what runs beside the MEs: the sound input, the controller (APC Mini MK2), thumbnails, the watchdog
    workers: Workers,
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
    watchdog::install();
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
        #[cfg(target_os = "macos")]
        next_check: Instant::now(),
        snaps: 0,
        snap_pending: false,
        error: None,
        mv_down: None,
        measure: None,
        workers: Workers::default(),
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

/// Threads and servers that run beside the MEs, each stopped (and joined) when its guard is dropped: in the reverse
/// order of their start.
#[derive(Default)]
struct Workers(Vec<Box<dyn std::any::Any>>);

impl Workers {
    fn start<T: 'static>(&mut self, guard: T) {
        self.0.push(Box::new(guard));
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        while let Some(w) = self.0.pop() {
            drop(w);
        }
    }
}

/// The internal show clock's thread, while no ME drives the clock: stopped and joined when dropped.
struct ClockThread {
    thread: Option<std::thread::JoinHandle<()>>,
    stop: Arc<AtomicBool>,
}

impl ClockThread {
    fn start(clock: &Arc<clock::Clock>, fps: f64) -> ClockThread {
        let stop = Arc::new(AtomicBool::new(false));
        ClockThread { thread: Some(clock.run_internal(fps, stop.clone())), stop }
    }
}

impl Drop for ClockThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
