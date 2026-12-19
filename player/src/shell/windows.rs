//! The output windows (HDMI, one per ME) and their displays: opened, hidden and moved as the switcher asks (the
//! `Windows` port), put on a display, its mode and refresh rate checked against the show's.

use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowLevel};

use laterna_core::Rate;
use laterna_core::api::command::{Command, MeId, OutputCommand, WindowCommand};
use laterna_switcher::me::OutSurface;
use laterna_switcher::render::multiview::Multiview;
use laterna_core::ports::Windows;

use super::Shell;

/// What the switcher asked of the windows.
pub(super) enum Ask {
    Window(usize, WindowCommand),
    OnTop(bool),
    DisplayRate(usize, Rate),
    Fps(usize, Rate),
}

/// The `Windows` port: asks go to the main thread (`Shell::windows_asked`), which keeps the refresh rates up to date.
pub(super) struct WindowPort {
    pub(super) asks: Mutex<Sender<Ask>>,
    /// per ME: its output window's display's refresh rate, Hz
    pub(super) hz: Arc<Mutex<Vec<f64>>>,
}

impl Windows for WindowPort {
    fn window(&self, me: usize, w: WindowCommand) {
        let _ = self.asks.lock().send(Ask::Window(me, w));
    }
    fn on_top(&self, on: bool) {
        let _ = self.asks.lock().send(Ask::OnTop(on));
    }
    fn display_rate(&self, me: usize, fps: Rate) {
        let _ = self.asks.lock().send(Ask::DisplayRate(me, fps));
    }
    fn fps(&self, me: usize, fps: Rate) {
        let _ = self.asks.lock().send(Ask::Fps(me, fps));
    }
    fn refresh_hz(&self, me: usize) -> f64 {
        self.hz.lock().get(me).copied().unwrap_or(0.0)
    }
}

/// An ME's output window.
pub(super) struct OutWin {
    /// presented by the ME thread while visible
    pub(super) surface: Arc<OutSurface>,
    pub(super) window: Window,
    pub(super) visible: bool,
    /// its display, switched to the show's mode while it is fullscreen
    #[cfg(target_os = "macos")]
    pub(super) switched: Option<crate::display::Switched>,
}

/// What the window side has of an ME.
pub(super) struct MeWindow {
    pub(super) name: String,
    /// its frame size
    pub(super) size: (i32, i32),
    pub(super) out: Option<OutWin>,
    pub(super) monitor: Option<MonitorHandle>,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fps: Rate,
    /// its output window goes fullscreen (configured, and the display is there)
    pub(super) full: bool,
}

impl Shell {
    /// What the switcher asked meanwhile.
    pub(super) fn windows_asked(&mut self, el: &ActiveEventLoop) {
        let asks: Vec<Ask> = self.asks.try_iter().collect();
        for a in asks {
            match a {
                Ask::Window(i, WindowCommand::Toggle) => {
                    let open = self.me_window(i).and_then(|b| b.out.as_ref()).is_some_and(|o| o.visible);
                    self.want_output.push((i, !open, false));
                }
                Ask::Window(i, WindowCommand::Fullscreen) => self.want_output.push((i, true, true)),
                Ask::Window(i, WindowCommand::Show { open, display }) => {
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
                Ask::OnTop(on) => {
                    if let Some((_, w)) = self.running.as_ref().and_then(|r| r.mv_window.as_ref()) {
                        w.set_window_level(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
                    }
                }
                Ask::DisplayRate(i, fps) => self.display_rate(i, fps),
                Ask::Fps(i, fps) => self.me_fps(i, fps),
            }
        }
        for (i, open, full) in std::mem::take(&mut self.want_output) {
            let name = self.me_window(i).map(|b| b.name.clone()).unwrap_or_default();
            match self.set_output(el, i, open, full) {
                Ok(()) => log::info!("{}: output window {}", name, if open { "open" } else { "hidden" }),
                Err(e) => log::warn!("{}: output window: {}", name, e),
            }
            let is = self.me_window(i).and_then(|b| b.out.as_ref()).is_some_and(|o| o.visible);
            self.send(Command::Outputs(OutputCommand::WindowShown(MeId(i), is)));
        }
        if Instant::now() >= self.next_displays {
            self.next_displays = Instant::now() + Duration::from_secs(1);
            let main = el.primary_monitor();
            let displays: Vec<String> = el
                .available_monitors()
                .enumerate()
                .map(|(k, m)| {
                    let (name, s) = (m.name().unwrap_or(format!("display {}", k)), m.size());
                    format!("{} {}×{}{}", name, s.width, s.height, if main.as_ref() == Some(&m) { " (main display)" } else { "" })
                })
                .collect();
            if displays != self.displays {
                self.displays = displays.clone();
                self.send(Command::Outputs(OutputCommand::Displays(displays)));
            }
        }
        #[cfg(target_os = "macos")]
        self.check_displays();
    }

    pub(super) fn me_window(&self, i: usize) -> Option<&MeWindow> {
        self.running.as_ref().and_then(|r| r.mes.get(i))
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
                r.switcher.present_window(i, None);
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
            let (w, h) = (b.size.0 as f64, b.size.1 as f64);
            let m = b.monitor.clone().or_else(|| el.primary_monitor());
            let fit = m.as_ref().map_or(1.0, |m| {
                let s = m.size().to_logical::<f64>(m.scale_factor());
                (s.width * 0.5 / w).min(s.height * 0.5 / h).min(1.0)
            });
            let window = el
                .create_window(Window::default_attributes().with_title(format!("Laterna Live — {} output", b.name)).with_inner_size(LogicalSize::new(w * fit, h * fit)))
                .map_err(|e| e.to_string())?;
            let surface = {
                let _turn = r.gl.turn();
                let s = r.gl.create_window_surface(crate::window::native_window(&window)?, vsync)?;
                crate::window::plain_output(&window);
                // the ME thread makes it current with its context
                r.gl.make_current_surfaceless();
                s
            };
            b.out = Some(OutWin { surface: Arc::new(OutSurface::new(surface, crate::display::refresh_waiter())), window, visible: false, #[cfg(target_os = "macos")] switched: None });
        }
        let o = b.out.as_mut().unwrap();
        o.window.set_visible(true);
        #[cfg(target_os = "macos")]
        if let Some(m) = b.monitor.as_ref().filter(|_| fullscreen) {
            use winit::platform::macos::MonitorHandleExtMacOS;
            let (id, size, fps) = (m.native_id(), crate::display::wanted_size(b.size), b.fps);
            if !self.opts.keep_display_mode && o.switched.is_none() {
                match crate::display::switch(id, size, fps) {
                    Ok(s) => o.switched = s,
                    Err(e) => said.push(format!("{}: {}", b.name, e)),
                }
            }
            if let Some(m) = crate::display::current(id) {
                said.push(format!("{}: output display {}{}", b.name, m, if o.switched.is_some() { " (switched for the show)" } else { "" }));
            }
        }
        if fullscreen {
            o.window.set_fullscreen(Some(Fullscreen::Borderless(b.monitor.clone())));
        }
        o.window.set_cursor_visible(!fullscreen);
        let size = o.window.inner_size();
        o.surface.set_size(size.width, size.height);
        if !o.visible {
            r.switcher.present_window(i, Some(o.surface.clone()));
        }
        o.visible = true;
        for s in said {
            log::info!("{}", s);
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
        for b in self.running.iter().flat_map(|r| &r.mes) {
            let Some(o) = b.out.as_ref().filter(|o| o.visible) else { continue };
            let id = o.window.fullscreen().and(o.window.current_monitor()).map(|m| m.native_id());
            let advice = id.and_then(|id| crate::display::check(id, crate::display::wanted_size(b.size), b.fps));
            if o.surface.set_advice(advice.clone()) {
                log::info!("{}: output display: {}", b.name, advice.unwrap_or("fits the show".into()));
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn display_rate(&mut self, i: usize, fps: Rate) {
        use winit::platform::macos::MonitorHandleExtMacOS;
        let Some(b) = self.running.as_mut().and_then(|r| r.mes.get_mut(i)) else { return };
        let Some(o) = b.out.as_mut().filter(|o| o.visible) else { return };
        let Some(m) = o.window.current_monitor() else { return };
        match crate::display::set_rate(m.native_id(), fps) {
            Ok(s) => {
                o.switched = Some(match o.switched.take() {
                    Some(old) => s.after(old),
                    None => s,
                });
                log::info!("{}: output display set to {} fps", b.name, fps);
            }
            Err(e) => log::warn!("{}: output display: {}", b.name, e),
        }
    }
    #[cfg(not(target_os = "macos"))]
    fn display_rate(&mut self, _: usize, _: f64) {
        log::info!("the display's refresh rate is set in the system's settings here");
    }

    /// ME `i` runs at `fps` from now on: the display its window is fullscreen on is switched to fit.
    fn me_fps(&mut self, i: usize, fps: Rate) {
        let keep = self.opts.keep_display_mode;
        let Some(b) = self.running.as_mut().and_then(|r| r.mes.get_mut(i)) else { return };
        b.fps = fps;
        #[cfg(target_os = "macos")]
        if let Some(o) = b.out.as_mut().filter(|o| o.visible && !keep) {
            use winit::platform::macos::MonitorHandleExtMacOS;
            let Some(m) = o.window.fullscreen().and(o.window.current_monitor()) else { return };
            match crate::display::switch(m.native_id(), crate::display::wanted_size(b.size), fps) {
                Ok(Some(s)) => {
                    o.switched = Some(match o.switched.take() {
                        Some(old) => s.after(old),
                        None => s,
                    });
                    log::info!("{}: output display switched for {} fps", b.name, fps);
                }
                Ok(None) => {}
                Err(e) => log::warn!("{}: output display: {}", b.name, e),
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = keep;
    }
}

impl Shell {
    /// MEs the switcher started again with new settings: their name, size and frame rate here, the multiview made
    /// anew on their frames, an output window handed to the new ME.
    pub(super) fn mes_rebuilt(&mut self, which: &[usize]) {
        let Some(r) = self.running.as_mut() else { return };
        let infos = r.switcher.mes();
        for &i in which {
            let (Some(m), Some(b)) = (infos.get(i), r.mes.get_mut(i)) else { continue };
            (b.name, b.size, b.fps) = (m.name.clone(), (m.frames.width, m.frames.height), m.fps);
            if let Some(o) = &b.out {
                o.window.set_title(&format!("Laterna Live — {} output", b.name));
                if o.visible {
                    r.switcher.present_window(i, Some(o.surface.clone()));
                }
            }
        }
        match Multiview::new(&r.gl, infos.iter().map(|m| m.frames.clone()).collect()) {
            Ok(mv) => {
                let mut old = std::mem::replace(&mut r.multiview, mv);
                let _turn = r.gl.turn();
                old.delete(&r.gl.gl);
            }
            Err(e) => log::warn!("multiview: {}", e),
        }
    }
}
