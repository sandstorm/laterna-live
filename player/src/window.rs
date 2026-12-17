//! `play`: runs one patch in real time in a window or fullscreen on a chosen display.
//!
//! The patch renders into the offscreen framebuffer at a fixed size (like every other output); each frame is
//! scaled into the window with black bars and swapped with vsync. Keys: F toggles fullscreen, Esc quits.
//! macOS: ANGLE (Metal) draws into the view's CALayer. Linux: X11 (Wayland sessions run it through XWayland).

use std::ffi::c_void;
use std::time::Instant;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

use laterna_cables::Patch;
use laterna_core::content::Content;
use crate::gl::{Headless, NativeDisplay, WindowSurface};
use crate::output::Output;

pub struct Options {
    pub width: i32,
    pub height: i32,
    pub fullscreen: bool,
    /// Index into the system's display list (0 = first); None = primary.
    pub display: Option<usize>,
    pub vsync: bool,
    pub title: String,
    /// --watch: reload the patch when this file changes
    pub watch: Option<std::path::PathBuf>,
    /// --control: WebSocket address for live control from a browser (bridge/native-bridge.js)
    pub control: Option<String>,
}

/// Notices changes of a file (modification time and size), checked at most every half second.
pub struct Watch {
    path: std::path::PathBuf,
    stamp: Option<(std::time::SystemTime, u64)>,
    checked: Instant,
}

impl Watch {
    pub fn new(path: std::path::PathBuf) -> Watch {
        let stamp = Watch::stamp_of(&path);
        Watch { path, stamp, checked: Instant::now() }
    }
    fn stamp_of(path: &std::path::Path) -> Option<(std::time::SystemTime, u64)> {
        std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
    }
    /// true once per change
    pub fn changed(&mut self) -> bool {
        if self.checked.elapsed().as_secs_f64() < 0.5 {
            return false;
        }
        self.checked = Instant::now();
        let stamp = Watch::stamp_of(&self.path);
        if stamp.is_some() && stamp != self.stamp {
            self.stamp = stamp;
            return true;
        }
        false
    }
}

/// Loads the patch once the GL context exists.
pub type LoadPatch = Box<dyn Fn(&Headless) -> Result<Patch, String>>;

/// `outputs` get every frame too (Syphon, …), before it is shown in the window.
pub fn run(opts: Options, outputs: Vec<Box<dyn Output>>, load: LoadPatch) -> Result<(), String> {
    let event_loop = event_loop()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App { opts, outputs, load, running: None, error: None };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

#[cfg(target_os = "linux")]
pub(crate) fn event_loop() -> Result<EventLoop<()>, String> {
    use winit::platform::x11::EventLoopBuilderExtX11;
    EventLoop::builder().with_x11().build().map_err(|e| e.to_string())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn event_loop() -> Result<EventLoop<()>, String> {
    EventLoop::new().map_err(|e| e.to_string())
}

struct App {
    opts: Options,
    outputs: Vec<Box<dyn Output>>,
    load: LoadPatch,
    running: Option<Running>,
    error: Option<String>,
}

struct Running {
    // field order = drop order: the patch (GL objects) before the context
    patch: Patch,
    surface: WindowSurface,
    gl: Headless,
    window: Window,
    monitor: Option<MonitorHandle>,
    /// animation time: even steps of the display's frame period (None: no vsync, the wall clock)
    steady: Option<(crate::steady::Steady, f64)>,
    epoch: Instant,
    /// when the patch's time started
    start: f64,
    frame: u64,
    watch: Option<Watch>,
    /// kept across patch reloads (op ids stay the same)
    control: Option<crate::control::Control>,
}

impl App {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<Running, String> {
        let monitor = match self.opts.display {
            Some(i) => Some(el.available_monitors().nth(i).ok_or(format!("--display {}: no such display", i))?),
            None => el.primary_monitor().or_else(|| el.available_monitors().next()),
        };
        // the window opens at the render size, shrunk to fit the display
        let (w, h) = (self.opts.width as f64, self.opts.height as f64);
        let fit = monitor.as_ref().map_or(1.0, |m| {
            let s = m.size().to_logical::<f64>(m.scale_factor());
            (s.width * 0.8 / w).min(s.height * 0.8 / h).min(1.0)
        });
        let mut attrs = Window::default_attributes().with_title(&self.opts.title).with_inner_size(LogicalSize::new(w * fit, h * fit));
        if self.opts.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(monitor.clone())));
        }
        let window = el.create_window(attrs).map_err(|e| e.to_string())?;
        window.set_cursor_visible(!self.opts.fullscreen);

        let gl = Headless::for_windows(self.opts.width, self.opts.height, native_display(&window)?)?;
        let surface = gl.create_window_surface(native_window(&window)?, self.opts.vsync)?;
        plain_output(&window);
        crate::display::stay_awake();
        eprintln!("renderer: {}", gl.gl.string(crate::gl::RENDERER));
        let patch = (self.load)(&gl)?;
        gl.bind_default();
        let watch = self.opts.watch.clone().map(Watch::new);
        let control = self.opts.control.as_deref().map(|a| crate::control::Control::listen(a, patch.engine.ops.len())).transpose()?;
        let refresh = window.current_monitor().or(monitor.clone()).and_then(|m| m.refresh_rate_millihertz()).filter(|r| *r > 0);
        let steady = refresh.filter(|_| self.opts.vsync).map(|r| (Default::default(), 1000.0 / r as f64));
        Ok(Running { patch, surface, gl, window, monitor, steady, epoch: Instant::now(), start: 0.0, frame: 0, watch, control })
    }

    fn fail(&mut self, el: &ActiveEventLoop, e: String) {
        self.error = Some(e);
        el.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.start(el) {
            Ok(r) => self.running = Some(r),
            Err(e) => self.fail(el, e),
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(r) = self.running.as_mut() else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::ScaleFactorChanged { .. } => plain_output(&r.window),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, repeat: false, .. }, .. } => {
                match logical_key.as_ref() {
                    Key::Named(NamedKey::Escape) => el.exit(),
                    Key::Character(c) if c.eq_ignore_ascii_case("f") => {
                        let full = r.window.fullscreen().is_none();
                        r.window.set_fullscreen(full.then(|| Fullscreen::Borderless(r.monitor.clone())));
                        r.window.set_cursor_visible(!full);
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                if r.watch.as_mut().is_some_and(|w| w.changed()) {
                    // a patch that does not load (a half-written file, a JSON error) keeps the running one
                    match (self.load)(&r.gl) {
                        Ok(patch) => {
                            r.gl.bind_default();
                            r.patch = patch;
                            r.start = r.epoch.elapsed().as_secs_f64().max(r.steady.as_ref().map_or(0.0, |(s, _)| s.time()));
                            eprintln!("patch reloaded");
                        }
                        Err(e) => eprintln!("reload failed, keeping the running patch: {}", e),
                    }
                }
                if let Some(c) = &r.control {
                    c.apply(&mut r.patch.engine);
                }
                let now = r.epoch.elapsed().as_secs_f64();
                let now = match &mut r.steady {
                    Some((s, period)) => s.advance(now, *period),
                    None => now,
                };
                r.patch.frame((now - r.start).max(0.0), r.gl.fbo);
                r.frame += 1;
                if let Err(e) = crate::output::present_all(&mut self.outputs, &r.gl, r.gl.fbo, r.frame) {
                    return self.fail(el, e);
                }
                let size = r.window.inner_size();
                if let Err(e) = r.gl.present(&r.surface, size.width as i32, size.height as i32) {
                    self.fail(el, e);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if crate::stop::asked() {
            el.exit();
        }
        if let Some(r) = &self.running {
            r.window.request_redraw();
        }
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        if let Some(r) = &self.running {
            for o in self.outputs.iter_mut() {
                o.close(&r.gl);
            }
            let mut errors = r.patch.engine.log.clone();
            errors.extend(r.patch.engine.cgl.errors.iter().cloned());
            for e in errors.iter().take(20) {
                eprintln!("{}", e);
            }
        }
        // let go of the cards here: after Cmd+Q the process ends without coming back from the event loop
        self.outputs.clear();
    }
}

pub(crate) fn native_display(window: &Window) -> Result<Option<NativeDisplay>, String> {
    let handle = window.display_handle().map_err(|e| e.to_string())?;
    Ok(match handle.as_raw() {
        RawDisplayHandle::Xlib(d) => Some(NativeDisplay {
            platform: crate::gl::EGL_PLATFORM_X11_KHR,
            display: d.display.map_or(std::ptr::null_mut(), |p| p.as_ptr()),
        }),
        _ => None,
    })
}

/// Output windows show their picture as it is, without what is behind them: macOS then need not mix them with other
/// windows. Called again when the window moved to a display with another scale (its pixels follow).
pub(crate) fn plain_output(window: &Window) {
    #[cfg(target_os = "macos")]
    {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
        unsafe {
            let host = metal_host_layer(h.ns_view.as_ptr(), window.scale_factor()) as *mut AnyObject;
            let _: () = msg_send![&*host, setOpaque: true];
            // the CAMetalLayer ANGLE made
            let layers: *mut AnyObject = msg_send![&*host, sublayers];
            if !layers.is_null() {
                let n: usize = msg_send![layers, count];
                for i in 0..n {
                    let l: *mut AnyObject = msg_send![layers, objectAtIndex: i];
                    let _: () = msg_send![l, setOpaque: true];
                }
            }
            let view = &*(h.ns_view.as_ptr() as *const AnyObject);
            let win: *mut AnyObject = msg_send![view, window];
            if !win.is_null() {
                let black: *mut AnyObject = msg_send![class!(NSColor), blackColor];
                let _: () = msg_send![win, setOpaque: true];
                let _: () = msg_send![win, setBackgroundColor: black];
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

pub(crate) fn native_window(window: &Window) -> Result<*mut c_void, String> {
    let handle = window.window_handle().map_err(|e| e.to_string())?;
    match handle.as_raw() {
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(h) => Ok(metal_host_layer(h.ns_view.as_ptr(), window.scale_factor())),
        RawWindowHandle::Xlib(h) => Ok(h.window as usize as *mut c_void),
        other => Err(format!("unsupported window system: {:?}", other)),
    }
}

/// ANGLE's Metal backend renders into a CAMetalLayer it attaches to the CALayer it is given.
#[cfg(target_os = "macos")]
fn metal_host_layer(ns_view: *mut c_void, scale: f64) -> *mut c_void {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    unsafe {
        let view = &*(ns_view as *const AnyObject);
        let _: () = msg_send![view, setWantsLayer: true];
        let layer: *mut AnyObject = msg_send![view, layer];
        let _: () = msg_send![&*layer, setContentsScale: scale];
        layer as *mut c_void
    }
}
