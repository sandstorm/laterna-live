//! An ME's output window: created on first use, shown (fullscreen on its display, switched to the show's mode)
//! or hidden; the ME thread presents into its surface.

use std::sync::Arc;

use laterna_switcher::me::OutSurface;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Fullscreen, Window};

use super::me_windows::OutWin;
use super::Shell;

impl Shell {
    /// Opens (first time: creates) or hides an ME's output window. Fullscreen goes to its display.
    pub(super) fn set_output(&mut self, el: &ActiveEventLoop, i: usize, open: bool, fullscreen: bool) -> Result<(), String> {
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
            let (id, size, fps) = (m.native_id(), crate::display::wanted_size(b.size), b.frame_rate);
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
}
