//! The window shell: the main thread of a running show. It opens the multiview window and the GL context the MEs share
//! their frames with, starts laterna-core's `Switcher` and the control surfaces, and then runs winit's event loop:
//! keys become `Command`s (keys.rs), the switcher's window asks are carried out (windows.rs), and the multiview is
//! drawn and shown (multiview.rs). Everything the show does is the switcher's; this is what must happen on the main
//! thread.
//!
//! On the show machine there is the multiview window (one row per ME: PVW left with a green tally, PGM right with a
//! red one, the active ME marked yellow on the left) and, per ME, an output window (O opens / hides it, F makes it
//! fullscreen on the display it is on; show.json `window` or `--fullscreen` / `--output-window` open it at start).
//! The terminal shows the log; Ctrl+C quits. `--no-window` runs without windows (outputs: Syphon, DeckLink, --snap),
//! the main loop paced at --fps.
//!
//! `--demo "<script>"` presses keys at fixed times, once: "0.5:2 1:space 2.2:snap 3:b 4:tab" (names: space, enter,
//! up, down, tab, ctrl+1..9, key1-auto …, bright-50 (the ME at 50 %), or the key's character; `snap` writes the
//! multiview to `--snap <dir>`/snap_N.png). `--seconds` quits after that long. Together with `--no-window` this is
//! the switcher's test.

mod keys;
mod multiview;
mod windows;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Window, WindowId, WindowLevel};

use laterna_base_gl::{self as gl, OffscreenGlContext, WindowSurface};
use laterna_core::command::Command;
use laterna_core::handle::Handle;
use laterna_core::multiview::Multiview;
use laterna_core::output::{NoWindows, OutputFactory, Windows};
use laterna_core::show::Show;
use laterna_core::store::ConfigStore;
use laterna_core::switcher::{self, Ending, Switcher, Wizard};

pub use keys::parse_script;
use keys::{script_key, window_key, KeyAction};
use multiview::{Running, MULTIVIEW_FPS};
use windows::{Ask, MeWindow, WindowPort};

use crate::surfaces::{Surfaces, Workers};

/// What the switcher is started with, once the multiview's GL context is there.
pub struct Start {
    pub switcher: switcher::Config,
    pub show: Show,
    /// the control surfaces and workers beside the switcher, started once it runs
    pub surfaces: Box<dyn FnOnce(&Switcher) -> Surfaces>,
}

pub struct Options {
    pub outputs: Arc<dyn OutputFactory>,
    /// where the Outputs page saves (None with --folder: changes last until quit)
    pub config: Option<Arc<dyn ConfigStore>>,
    pub wizard: Option<Wizard>,
    /// show.json "keepDisplayMode": an output's display is not switched to the show's mode
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub keep_display_mode: bool,
    pub vsync: bool,
    /// --demo "<script>": (seconds, key) pressed at that time, once
    pub script: Vec<(f64, String)>,
    pub snap_dir: Option<PathBuf>,
    /// --seconds: quit after this long
    pub seconds: Option<f64>,
    /// --no-window: outputs only, the main loop paced at this rate
    pub no_window: bool,
    pub fps: f64,
    /// the measuring run's table goes here too
    pub measure_out: Option<PathBuf>,
}

/// The main thread's part of a running show.
struct Shell {
    opts: Options,
    /// taken by `start`
    start: Option<Start>,
    handle: Option<Handle>,
    running: Option<Running>,
    /// what runs beside the switcher: control surfaces, the sound input, thumbnails
    workers: Workers,
    /// the switcher's asks of the windows, and the refresh rates it reads (`WindowPort`)
    asks: Receiver<Ask>,
    port: Option<Arc<WindowPort>>,
    hz: Arc<Mutex<Vec<f64>>>,
    /// per ME: the scene under the keys' cursor
    cursor: Vec<Option<String>>,
    script: Vec<(f64, String)>,
    pending: Vec<KeyAction>,
    /// http://127.0.0.1:<port> and the PIN, for E
    local_web: Option<(String, String)>,
    ctrl: bool,
    quit_armed: Option<Instant>,
    quit: bool,
    /// quit and start again
    restart: bool,
    closed: bool,
    /// (ME, open, fullscreen) at the next chance (needs the event loop)
    want_output: Vec<(usize, bool, bool)>,
    /// the displays connected, as last told to the switcher
    displays: Vec<String>,
    started: Instant,
    /// the multiview's next frame (it is drawn at MULTIVIEW_FPS, without waiting for the display: a swap that
    /// waits holds ANGLE's lock and would stall the MEs)
    next_mv: Instant,
    next_displays: Instant,
    /// when the output windows' displays are looked at again (`check_displays`)
    #[cfg(target_os = "macos")]
    next_check: Instant,
    snaps: usize,
    /// P: taken in the next frame (with the GL turn)
    snap_pending: bool,
    error: Option<String>,
    /// the multiview window failed: when it is tried again
    mv_down: Option<Instant>,
}

pub fn run(mut opts: Options, start: Start) -> Result<(), String> {
    crate::stop::install();
    let script = std::mem::take(&mut opts.script);
    let (asks_tx, asks) = channel();
    let hz: Arc<Mutex<Vec<f64>>> = Default::default();
    let port = (!opts.no_window).then(|| Arc::new(WindowPort { asks: Mutex::new(asks_tx), hz: hz.clone() }));
    let no_window = opts.no_window;
    let mut shell = Shell {
        opts,
        start: Some(start),
        handle: None,
        running: None,
        workers: Workers::default(),
        asks,
        port,
        hz,
        cursor: vec![],
        script,
        pending: vec![],
        local_web: None,
        ctrl: false,
        quit_armed: None,
        quit: false,
        restart: false,
        closed: false,
        want_output: vec![],
        displays: vec![],
        started: Instant::now(),
        next_mv: Instant::now(),
        next_displays: Instant::now(),
        #[cfg(target_os = "macos")]
        next_check: Instant::now(),
        snaps: 0,
        snap_pending: false,
        error: None,
        mv_down: None,
    };
    if no_window {
        let r = shell.run_headless();
        shell.close();
        return r.and(shell.error.map_or(Ok(()), Err));
    }
    let event_loop = crate::window::event_loop()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let r = event_loop.run_app(&mut shell).map_err(|e| e.to_string());
    shell.close();
    r?;
    shell.error.map_or(Ok(()), Err)
}

impl Shell {
    /// Starts the switcher (its MEs sharing textures with `gl`), the multiview and the control surfaces.
    fn start(&mut self, gl: OffscreenGlContext, mv_window: Option<(WindowSurface, Window)>, el: Option<&ActiveEventLoop>) -> Result<(), String> {
        let Some(Start { switcher: config, show, surfaces }) = self.start.take() else { return Ok(()) };
        crate::display::stay_awake();
        if let Some(n) = crate::restart::note() {
            log::info!("{}", n);
        }
        let renderer = gl.gl.string(gl::RENDERER);
        log::info!("renderer: {}", renderer);
        // ANGLE on its OpenGL backend breaks with contexts used from several threads at once: take turns there
        // (LATERNA_GL_SERIAL=1 / 0 forces it on / off)
        let serial = match std::env::var("LATERNA_GL_SERIAL").as_deref() {
            Ok("1") => true,
            Ok("0") => false,
            _ => renderer.contains("ANGLE") && renderer.contains("OpenGL"),
        };
        gl::SERIALIZE.store(serial, Ordering::Relaxed);
        if serial {
            log::info!("GL serialized: the MEs take turns on the GPU (ANGLE OpenGL backend)");
        }
        let groups = show.catalog.groups().len();
        log::info!("{} scenes in {} group{}", show.catalog.scenes().len(), groups, if groups == 1 { "" } else { "s" });
        let windows: Arc<dyn Windows> = match &self.port {
            Some(p) => p.clone(),
            None => Arc::new(NoWindows),
        };
        let ports = switcher::Ports { outputs: self.opts.outputs.clone(), config: self.opts.config.clone(), windows, wizard: self.opts.wizard, log: log_lines, gl: gl.share_group() };
        let switcher = Switcher::start(config, show, ports)?;
        let mut mes = vec![];
        for (i, m) in switcher.mes().iter().enumerate() {
            // a display that is not connected (the show's HDMI output on a laptop alone): a plain window on the main
            // display instead, so the show still starts
            let mut missing = false;
            let monitor = match (m.window, el) {
                (Some((Some(d), _)), Some(el)) => match el.available_monitors().nth(d) {
                    Some(mon) => Some(mon),
                    None => {
                        log::warn!("{}: display {} is not connected: output window on the main display, not fullscreen", m.name, d);
                        missing = true;
                        el.primary_monitor().or_else(|| el.available_monitors().next())
                    }
                },
                (_, Some(el)) => el.primary_monitor().or_else(|| el.available_monitors().next()),
                _ => None,
            };
            let full = m.window.is_some_and(|w| w.1) && !missing;
            if m.window_open && el.is_some() {
                self.want_output.push((i, true, full));
            }
            mes.push(MeWindow { name: m.name.clone(), size: (m.frames.width, m.frames.height), out: None, monitor, fps: m.fps, full });
        }
        let multiview = Multiview::new(&gl, switcher.mes().iter().map(|m| m.frames.clone()).collect())?;
        if let Some((_, w)) = &mv_window {
            let (mw, mh) = multiview.size();
            let _ = w.request_inner_size(LogicalSize::new(960.0, 960.0 * mh as f64 / mw as f64));
        }
        let s = surfaces(&switcher);
        self.workers = s.workers;
        self.local_web = s.local_web;
        self.handle = Some(switcher.handle());
        self.running = Some(Running { switcher, mes, multiview, gl, mv_window });
        self.started = Instant::now();
        crate::restart::started();
        Ok(())
    }

    fn run_headless(&mut self) -> Result<(), String> {
        let gl = OffscreenGlContext::new(16, 16)?;
        self.start(gl, None, None)?;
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
                std::thread::sleep(Duration::from_secs_f64(next - now));
            }
        }
        Ok(())
    }

    fn send(&self, c: Command) {
        if let Some(h) = &self.handle {
            h.send(c);
        }
    }

    /// One frame of the main thread: keys, the script, the multiview.
    fn step(&mut self) {
        let Some(r) = &self.running else { return };
        r.switcher.alive();
        match r.switcher.ending() {
            Some(Ending::Measured) => self.quit = true,
            Some(Ending::Restart) => self.restart = true,
            None => {}
        }
        let rebuilt = r.switcher.rebuilt();
        if !rebuilt.is_empty() {
            self.mes_rebuilt(&rebuilt);
        }
        if self.restart {
            crate::restart::again();
            self.quit = true;
        }
        let now = self.started.elapsed().as_secs_f64();
        if self.quit || self.opts.seconds.is_some_and(|s| now >= s) || crate::stop::asked() {
            self.quit = true;
            return;
        }
        for k in std::mem::take(&mut self.pending) {
            self.key(k);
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
        self.draw(snap);
    }

    /// Lets go of everything, the outputs above all; a second call does nothing.
    fn close(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        // the workers in reverse order: the controller goes dark, the sound input stops
        self.workers = Workers::default();
        if let Some(r) = &self.running {
            let renderer = {
                let _turn = r.gl.turn();
                r.gl.gl.string(gl::RENDERER)
            };
            if let Some(t) = r.switcher.measure_report(&renderer) {
                println!("\n{}", t);
                if let Some(f) = &self.opts.measure_out {
                    let dir = f.parent().filter(|d| !d.as_os_str().is_empty());
                    match dir.map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(f, &t)) {
                        Ok(()) => println!("written to {}", f.display()),
                        Err(e) => println!("{}: {}", f.display(), e),
                    }
                }
            }
        }
        // a stuck patch can hold the GL turn all of this waits for
        let _ = std::thread::Builder::new().name("quit".into()).spawn(|| {
            std::thread::sleep(QUIT_WAIT);
            eprintln!("quit: something hangs, ending anyway");
            crate::restart::start_again_if_asked();
            std::process::exit(1);
        });
        // the switcher ends: the state is written, the MEs close their outputs
        self.running = None;
    }

    fn open_windows(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let on_top = self.start.as_ref().is_none_or(|s| s.switcher.on_top);
        let attrs = Window::default_attributes()
            .with_title("Laterna Live — multiview")
            .with_inner_size(LogicalSize::new(960.0, 540.0))
            .with_window_level(if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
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
        self.start(gl, Some((mv_surface, mv_window)), Some(el))
    }
}

/// The log's newest lines as a person reads them (the snapshot's).
fn log_lines(n: usize) -> Vec<String> {
    laterna_base_log::last(n).iter().map(|l| l.to_string()).collect()
}

/// How long quitting may take before the process ends anyway (longer than the sources' own wait).
const QUIT_WAIT: Duration = Duration::from_secs(20);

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
        if self.running.is_some() {
            self.windows_asked(el);
        }
        if crate::stop::asked() {
            el.exit();
        }
        if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
            let now = Instant::now();
            if now >= self.next_mv {
                w.request_redraw();
                let period = Duration::from_secs_f64(1.0 / MULTIVIEW_FPS);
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
