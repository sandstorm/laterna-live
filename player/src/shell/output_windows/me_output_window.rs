//! One ME's output window: created on first use, shown (fullscreen on its display, switched to the show's mode) or
//! hidden; the ME thread presents into its surface.

use std::sync::Arc;

use laterna_base_gl::OffscreenGlContext;
use laterna_core::show::config::MeName;
use laterna_core::FrameRate;
use laterna_switcher::me::OutSurface;
use laterna_switcher::switcher::{MeInfo, Switcher};
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowId};

/// How every output window is made and shown (from the command line and show.json).
#[derive(Clone, Copy)]
pub(in crate::shell) struct OutputWindowSettings {
    /// the window surfaces wait for the display's refresh (not `--no-vsync`)
    pub(in crate::shell) vsync: bool,
    /// show.json "keepDisplayMode": a fullscreen window's display is not switched to the show's mode
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(in crate::shell) keep_display_mode: bool,
}

/// What the main thread knows of one ME's output window, whether it is created yet or not.
pub(super) struct MeOutputWindow {
    /// The ME's name, for the window's title and the log. Changes when the switcher rebuilds the ME.
    pub(super) name: MeName,
    /// The ME's frame size in pixels: the window's size when it is created, the display mode it asks for.
    pub(super) size: (i32, i32),
    /// The ME's frame rate: the display mode a fullscreen window asks for. Set at the start, when the switcher
    /// rebuilds the ME, and on an `OutputWindowRequest::FrameRate`.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) frame_rate: FrameRate,
    /// The display the window goes to: the configured one, or the one a request named. `None` only without displays.
    pub(super) display: Option<MonitorHandle>,
    /// The window goes fullscreen when shown: configured (and its display is connected), or a request named a display.
    pub(super) fullscreen: bool,
    /// The window itself, created the first time it is shown and kept while hidden. `None` before that.
    pub(super) native: Option<NativeWindow>,
}

/// A created output window and the GL surface the ME presents into.
pub(super) struct NativeWindow {
    /// the surface, presented into by the ME thread while `visible`
    pub(super) surface: Arc<OutSurface>,
    pub(super) window: Window,
    /// the window is shown (and the ME has its surface)
    pub(super) visible: bool,
    /// its display, switched to the show's mode while the window is fullscreen; switched back when dropped
    #[cfg(target_os = "macos")]
    pub(super) switched: Option<crate::display::Switched>,
}

impl MeOutputWindow {
    /// ME `m` at the start; `display` from its configuration (see `OutputWindows::new`).
    pub(super) fn new(m: &MeInfo, display: Option<MonitorHandle>, fullscreen: bool) -> MeOutputWindow {
        MeOutputWindow { name: m.name.clone(), size: (m.frames.width, m.frames.height), frame_rate: m.frame_rate, display, fullscreen, native: None }
    }

    /// The window is shown fullscreen.
    pub(super) fn is_fullscreen(&self) -> bool {
        self.visible().is_some_and(|o| o.window.fullscreen().is_some())
    }

    /// The window, if it is shown.
    pub(super) fn visible(&self) -> Option<&NativeWindow> {
        self.native.as_ref().filter(|o| o.visible)
    }

    /// ME `me` was rebuilt as `m`: its name, size and frame rate from there; a shown window goes to the new ME.
    pub(super) fn rebuilt(&mut self, me: usize, m: &MeInfo, switcher: &Switcher) {
        (self.name, self.size, self.frame_rate) = (m.name.clone(), (m.frames.width, m.frames.height), m.frame_rate);
        if let Some(o) = &self.native {
            o.window.set_title(&format!("Laterna Live — {} output", self.name));
            if o.visible {
                switcher.present_window(me, Some(o.surface.clone()));
            }
        }
    }

    /// Hides the window; its ME has let go of it (`Switcher::release_windows`). `give_back`: its display gets its own
    /// mode back (not while an ME may still present).
    pub(super) fn hide(&mut self, give_back: bool) {
        let Some(o) = &mut self.native else { return };
        o.window.set_fullscreen(None);
        o.window.set_visible(false);
        o.visible = false;
        o.surface.set_advice(None);
        #[cfg(target_os = "macos")]
        if give_back {
            drop(o.switched.take());
        }
        #[cfg(not(target_os = "macos"))]
        let _ = give_back;
    }

    /// Shows the window of ME `me` (the first time: creates it), fullscreen on its display or floating.
    pub(super) fn show(&mut self, me: usize, fullscreen: bool, el: &ActiveEventLoop, gl: &OffscreenGlContext, switcher: &Switcher, settings: OutputWindowSettings) -> Result<(), String> {
        #[allow(unused_mut)]
        let mut said: Vec<String> = vec![];
        if self.native.is_none() {
            self.native = Some(self.create(el, gl, settings)?);
        }
        let o = self.native.as_mut().unwrap();
        o.window.set_visible(true);
        #[cfg(target_os = "macos")]
        if let Some(m) = self.display.as_ref().filter(|_| fullscreen) {
            use winit::platform::macos::MonitorHandleExtMacOS;
            let (id, size, fps) = (m.native_id(), crate::display::wanted_size(self.size), self.frame_rate);
            if !settings.keep_display_mode && o.switched.is_none() {
                match crate::display::switch(id, size, fps) {
                    Ok(s) => o.switched = s,
                    Err(e) => said.push(format!("{}: {}", self.name, e)),
                }
            }
            if let Some(m) = crate::display::current(id) {
                said.push(format!("{}: output display {}{}", self.name, m, if o.switched.is_some() { " (switched for the show)" } else { "" }));
            }
        }
        if fullscreen {
            o.window.set_fullscreen(Some(Fullscreen::Borderless(self.display.clone())));
        } else if o.window.fullscreen().is_some() {
            // back to a floating window: its display gets its own mode back
            o.window.set_fullscreen(None);
            #[cfg(target_os = "macos")]
            if !settings.keep_display_mode {
                drop(o.switched.take());
            }
        }
        o.window.set_cursor_visible(!fullscreen);
        let size = o.window.inner_size();
        o.surface.set_size(size.width, size.height);
        if !o.visible {
            switcher.present_window(me, Some(o.surface.clone()));
        }
        o.visible = true;
        for s in said {
            log::info!("{}", s);
        }
        Ok(())
    }

    /// The window (hidden), half its display's size at most, and its surface.
    fn create(&self, el: &ActiveEventLoop, gl: &OffscreenGlContext, settings: OutputWindowSettings) -> Result<NativeWindow, String> {
        let (w, h) = (self.size.0 as f64, self.size.1 as f64);
        let m = self.display.clone().or_else(|| el.primary_monitor());
        let fit = m.as_ref().map_or(1.0, |m| {
            let s = m.size().to_logical::<f64>(m.scale_factor());
            (s.width * 0.5 / w).min(s.height * 0.5 / h).min(1.0)
        });
        let window = el
            .create_window(Window::default_attributes().with_title(format!("Laterna Live — {} output", self.name)).with_inner_size(LogicalSize::new(w * fit, h * fit)))
            .map_err(|e| e.to_string())?;
        let surface = {
            let _turn = gl.turn();
            let s = gl.create_window_surface(crate::window::native_window(&window)?, settings.vsync)?;
            crate::window::plain_output(&window);
            // the ME thread makes it current with its context
            gl.make_current_surfaceless();
            s
        };
        Ok(NativeWindow {
            surface: Arc::new(OutSurface::new(surface, crate::display::refresh_waiter())),
            window,
            visible: false,
            #[cfg(target_os = "macos")]
            switched: None,
        })
    }

    /// Every frame: the shown window's size and display handed to its ME; its display's refresh rate in Hz (0: hidden).
    pub(super) fn track(&self) -> f64 {
        let Some(o) = self.visible() else { return 0.0 };
        let size = o.window.inner_size();
        o.surface.set_size(size.width, size.height);
        #[cfg(target_os = "macos")]
        if let Some(m) = o.window.current_monitor() {
            use winit::platform::macos::MonitorHandleExtMacOS;
            o.surface.set_display(m.native_id());
        }
        o.surface.set_refresh(o.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).unwrap_or(0));
        o.surface.hz()
    }

    /// Whether `id` is this ME's window.
    pub(super) fn is(&self, id: WindowId) -> bool {
        self.native.as_ref().is_some_and(|o| o.window.id() == id)
    }
}
