//! `OpenWindow`: one window of the show, made when its output is first open and kept, hidden, while it is not. A
//! presenting thread draws into its surface; here it gets its place, its look and its size.

use std::sync::Arc;

use laterna_base_gl::OffscreenGlContext;
use laterna_core::ports::{ShownWindow, WindowUse};
use laterna_core::show::routing::display::DisplayId;
use laterna_core::show::routing::output_window::WindowId;
use laterna_switcher::PresentedWindow;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowAttributes, WindowLevel};

/// How the windows are made and shown (from the command line and show.json).
#[derive(Clone, Copy)]
pub(in crate::shell) struct WindowSettings {
    /// the window surfaces wait for the display's refresh (not `--no-vsync`)
    pub(in crate::shell) vsync: bool,
    /// show.json "keepDisplayMode": the display a window fills is not switched to the show's mode
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(in crate::shell) keep_display_mode: bool,
}

/// A window of the show that is there.
pub(super) struct OpenWindow {
    /// As the show wants it.
    pub(super) shown: ShownWindow,
    /// As the thread that presents to it has it.
    pub(super) presented: Arc<PresentedWindow>,
    pub(super) window: Window,
    /// It is on the screen (and the presenting threads have it).
    pub(super) visible: bool,
    /// The display it fills. `None`: a window on a display.
    pub(super) filled: Option<MonitorHandle>,
    /// Its display is not connected: a plain window on the main one, until it is.
    pub(super) misplaced: bool,
    /// The display it fills, switched to the show's mode; switched back when dropped.
    #[cfg(target_os = "macos")]
    pub(super) switched: Option<crate::display::Switched>,
}

/// The display numbered `display`.
pub(super) fn monitor(el: &ActiveEventLoop, display: DisplayId) -> Option<MonitorHandle> {
    el.available_monitors().nth(display.0)
}

fn main_display(el: &ActiveEventLoop) -> Option<MonitorHandle> {
    el.primary_monitor().or_else(|| el.available_monitors().next())
}

impl OpenWindow {
    /// The window for `shown`, hidden, and its surface.
    pub(super) fn create(shown: ShownWindow, el: &ActiveEventLoop, gl: &OffscreenGlContext, settings: WindowSettings) -> Result<OpenWindow, String> {
        let attributes = Window::default_attributes().with_title(&shown.title).with_visible(false).with_inner_size(first_size(&shown, el));
        let attributes = if shown.shows == WindowUse::Multiview { without_title_bar(attributes) } else { attributes };
        let window = el.create_window(attributes).map_err(|e| e.to_string())?;
        let surface = {
            let _turn = gl.turn();
            let surface = gl.create_window_surface(crate::window::native_window(&window)?, settings.vsync)?;
            crate::window::plain_output(&window);
            // the presenting thread makes it current with its context
            gl.make_current_surfaceless();
            surface
        };
        Ok(OpenWindow {
            shown,
            presented: Arc::new(PresentedWindow::new(surface, crate::display::refresh_waiter())),
            window,
            visible: false,
            filled: None,
            misplaced: false,
            #[cfg(target_os = "macos")]
            switched: None,
        })
    }

    pub(super) fn id(&self) -> WindowId {
        self.shown.window.id
    }

    /// On the screen as `shown` says: on its display, filling it or not, afloat or not. `settings.keep_display_mode`: the
    /// display it fills keeps its mode.
    pub(super) fn show(&mut self, shown: &ShownWindow, el: &ActiveEventLoop, settings: WindowSettings) {
        let wanted = shown.window.display.map(|display| (display, monitor(el, display)));
        self.misplaced = matches!(wanted, Some((_, None)));
        if let Some((display, None)) = wanted {
            log::warn!("{}: display {} is not connected: a window on the main display", shown.title, display.0 + 1);
        }
        let on = wanted.and_then(|(_, monitor)| monitor);
        let moves = !self.visible || self.shown.window.display != shown.window.display;
        self.shown = shown.clone();
        self.window.set_title(&shown.title);
        self.window.set_visible(true);
        let fills = if shown.window.full_screen.0 && !self.misplaced { on.clone().or_else(|| main_display(el)) } else { None };
        if self.filled != fills {
            self.fill(fills, settings);
        }
        if let Some(monitor) = on.filter(|_| moves && self.filled.is_none()) {
            self.center_on(&monitor);
        }
        self.window.set_window_level(if shown.window.afloat() { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
        self.window.set_cursor_visible(self.filled.is_none() || shown.shows == WindowUse::Multiview);
        self.visible = true;
        self.track();
    }

    /// Fills `display` (None: a window again, the display it filled gets its own mode back).
    fn fill(&mut self, display: Option<MonitorHandle>, settings: WindowSettings) {
        if self.filled.take().is_some() {
            // (to another display too: the window system moves no full screen window)
            self.window.set_fullscreen(None);
            #[cfg(target_os = "macos")]
            drop(self.switched.take());
        }
        let Some(display) = display else { return };
        self.filled = Some(display.clone());
        self.switch_display(settings);
        self.window.set_fullscreen(Some(Fullscreen::Borderless(Some(display))));
    }

    fn center_on(&self, monitor: &MonitorHandle) {
        let (at, area, size) = (monitor.position(), monitor.size(), self.window.outer_size());
        let middle = |area: u32, size: u32| (area as i32 - size as i32) / 2;
        self.window.set_outer_position(PhysicalPosition::new(at.x + middle(area.width, size.width), at.y + middle(area.height, size.height)));
    }

    /// Off the screen; nobody presents to it any more (`Switcher::release_windows`). `give_back`: its display gets its own
    /// mode back (not while a thread may still present).
    pub(super) fn hide(&mut self, give_back: bool) {
        self.window.set_fullscreen(None);
        self.window.set_visible(false);
        (self.visible, self.filled) = (false, None);
        self.presented.set_advice(None);
        #[cfg(target_os = "macos")]
        if give_back {
            drop(self.switched.take());
        }
        #[cfg(not(target_os = "macos"))]
        let _ = give_back;
    }

    /// Every round: the window's size and display for the thread that presents to it; the display's refresh rate in Hz.
    pub(super) fn track(&self) -> f64 {
        let size = self.window.inner_size();
        self.presented.set_size(size.width, size.height);
        #[cfg(target_os = "macos")]
        if let Some(m) = self.window.current_monitor() {
            use winit::platform::macos::MonitorHandleExtMacOS;
            self.presented.set_display(m.native_id());
        }
        self.presented.set_refresh(self.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).unwrap_or(0));
        self.presented.hz()
    }
}

/// The multiview: 960 wide; an ME's picture: at its size, half its display at most.
fn first_size(shown: &ShownWindow, el: &ActiveEventLoop) -> LogicalSize<f64> {
    let (width, height) = (shown.size.0 as f64, shown.size.1 as f64);
    if shown.shows == WindowUse::Multiview {
        return LogicalSize::new(960.0, 960.0 * height / width);
    }
    let on = shown.window.display.and_then(|display| monitor(el, display)).or_else(|| main_display(el));
    let fit = on.map_or(1.0, |monitor| {
        let area = monitor.size().to_logical::<f64>(monitor.scale_factor());
        (area.width * 0.5 / width).min(area.height * 0.5 / height).min(1.0)
    });
    LogicalSize::new(width * fit, height * fit)
}

/// The picture fills the window, which still moves (drag anywhere) and resizes (edges).
fn without_title_bar(attributes: WindowAttributes) -> WindowAttributes {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowAttributesExtMacOS;
        attributes
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true)
            .with_titlebar_buttons_hidden(true)
            .with_movable_by_window_background(true)
    }
    #[cfg(not(target_os = "macos"))]
    attributes
}
