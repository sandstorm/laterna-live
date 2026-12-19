//! The output windows (HDMI, one per ME) and their displays: opened and closed by command, put on a display, its mode
//! and refresh rate checked against the show's.

use super::*;

pub(super) struct OutWin {
    /// presented by the ME thread while visible
    pub(super) surface: Arc<me::OutSurface>,
    pub(super) window: Window,
    pub(super) visible: bool,
    /// its display, switched to the show's mode while it is fullscreen
    #[cfg(target_os = "macos")]
    pub(super) switched: Option<crate::display::Switched>,
}

impl Shell {
    pub(super) fn open_windows(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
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
    pub(super) fn set_output(&mut self, el: &ActiveEventLoop, i: usize, open: bool, fullscreen: bool) -> Result<(), String> {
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
            b.out = Some(OutWin { surface: Arc::new(me::OutSurface::new(surface, crate::display::refresh_waiter())), window, visible: false, #[cfg(target_os = "macos")] switched: None });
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
            log::info!("{}", s);
        }
        Ok(())
    }

    /// Every second: do the fullscreen outputs' displays fit the show? The control page and the log say what is wrong.
    #[cfg(target_os = "macos")]
    pub(super) fn check_displays(&mut self) {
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
            log::info!("{}", s);
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn display_rate(&mut self, i: usize) {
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
        log::info!("{}", text);
    }
    #[cfg(not(target_os = "macos"))]
    pub(super) fn display_rate(&mut self, _: usize) {
        log::info!("the display's refresh rate is set in the system's settings here");
    }

    /// The show runs at this rate from now on: its internal clock, the MEs without a rate of their own (one with a
    /// DeckLink card keeps the card's), and the displays their outputs are full screen on.
    pub(super) fn set_show_fps(&mut self, fps: f64) {
        self.opts.fps = fps;
        if self.clock_thread.take().is_some() {
            self.clock_thread = self.clock.as_ref().map(|c| ClockThread::start(c, fps));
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
            log::info!("{}", s);
        }
    }

    pub(super) fn show_rate(&mut self, i: usize) {
        let Some(r) = self.running.as_mut() else { return };
        let hz = r.mes[i].out.as_ref().map_or(0.0f64, |o| o.surface.hz()).round();
        if hz < 1.0 {
            return;
        }
        if self.clock_thread.is_some() {
            return log::info!("the show has an internal clock: its frame rate is set on the Outputs page");
        }
        self.opts.fps = hz;
        // an ME with a DeckLink card keeps the card's rate
        for b in &mut r.mes {
            b.fps = hz;
            b.h.send(Cmd::Fps(hz));
        }
        log::info!("the show runs at {} fps until it ends (show.json: \"fps\": {})", hz, hz);
    }

}
