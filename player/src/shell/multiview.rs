//! The multiview on the main thread: laterna-core's `Multiview` drawn at MULTIVIEW_FPS and presented into its window
//! (headless: only for `--screenshot-dir`), the output windows' sizes and displays handed to their MEs.

use std::time::{Duration, Instant};

use winit::window::Window;

use laterna_base_gl::{OffscreenGlContext, WindowSurface};
use laterna_switcher::render::multiview::Multiview;
use laterna_core::show::route;
use laterna_core::show::settings::WindowMode;
use laterna_switcher::switcher::Switcher;

use super::me_windows::MeWindow;
use super::Shell;

/// The multiview's frame rate (the main thread's pace; the outputs run at their MEs').
pub(super) const MULTIVIEW_FPS: f64 = 60.0;

/// Field order = drop order (after `drop` deleted the multiview's framebuffers): the switcher (the MEs end and free
/// their GL objects), the output windows, the context.
pub(super) struct Running {
    pub(super) switcher: Switcher,
    pub(super) mes: Vec<MeWindow>,
    pub(super) multiview: Multiview,
    pub(super) gl: OffscreenGlContext,
    pub(super) mv_window: Option<(WindowSurface, Window)>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _turn = self.gl.turn();
        self.multiview.delete(&self.gl.gl);
    }
}

impl Shell {
    /// The multiview drawn and shown; `screenshot`: then saved as a screenshot (P).
    pub(super) fn draw(&mut self, screenshot: bool) {
        let Some(s) = self.switcher.as_ref().map(|h| h.snapshot()) else { return };
        let r = self.running.as_mut().unwrap();
        let guard = r.gl.turn();
        r.multiview.draw(&r.gl, &s);
        // the output windows are presented by their MEs (their size and display from here)
        let mut hz = self.output_windows.hz.lock();
        hz.resize(r.mes.len(), 0.0);
        for (i, b) in r.mes.iter().enumerate() {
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
            hz[i] = b.out.as_ref().filter(|o| o.visible).map_or(0.0, |o| o.surface.hz());
        }
        drop(hz);
        let (mw, mh) = r.multiview.size();
        let mut res = Ok(());
        let shown = self.multiview.down_until.is_none_or(|again| Instant::now() >= again);
        if let Some((surface, window)) = r.mv_window.as_ref().filter(|_| shown) {
            let size = window.inner_size();
            res = r.gl.present_from(surface, size.width as i32, size.height as i32, r.multiview.fbo(), mw, mh, Some(0));
            if res.is_err() {
                r.gl.make_current_surfaceless();
            }
        }
        let png = screenshot.then(|| (r.multiview.size(), r.multiview.read_rgba(&r.gl)));
        r.multiview.done(&r.gl.gl);
        drop(guard);
        if let Some(((w, h), px)) = png {
            self.screenshot(w as u32, h as u32, &px);
        }
        // the multiview shows the show, it is not the show: the MEs go on, its window is tried again every second
        let mut down = None;
        match res {
            Ok(()) if shown => {
                if self.multiview.down_until.take().is_some() {
                    log::info!("multiview: back");
                }
            }
            Ok(()) => {}
            Err(e) => {
                if self.multiview.down_until.is_none() {
                    log::warn!("multiview: {} (the MEs go on)", e);
                }
                self.multiview.down_until = Some(Instant::now() + Duration::from_secs(1));
                down = Some(format!("multiview: {}", e));
            }
        }
        let stopped = s.mes.iter().find_map(|m| m.view.error.as_ref().map(|e| format!("ME {}: {}", m.name, e)));
        let down = s.mes.iter().find_map(|m| m.view.down.first().map(|(r, e)| format!("ME {}: {}: {}", m.name, route::describe(r), e))).or(down);
        if let (Some(e), true) = (stopped, self.opts.window_mode == WindowMode::Headless) {
            // a test run (no windows) fails when an ME stops; with windows the operator sees it and goes on
            self.quitting.error = Some(e);
            self.quitting.quit = true;
        } else if self.opts.seconds.is_some() && self.quitting.error.is_none() {
            // a test run goes on without a failed output, and fails at its end
            self.quitting.error = down;
        }
    }

    fn screenshot(&mut self, w: u32, h: u32, rgba: &[u8]) {
        let Some(dir) = self.opts.screenshot_dir.clone() else { return log::info!("screenshot: no --screenshot-dir <dir>") };
        let _ = std::fs::create_dir_all(&dir);
        self.multiview.screenshots += 1;
        let file = dir.join(format!("screenshot_{}.png", self.multiview.screenshots));
        match std::fs::write(&file, laterna_base_media::png::encode_rgba(w, h, rgba)) {
            Ok(()) => log::info!("screenshot: {}", file.display()),
            Err(e) => log::warn!("{}: {}", file.display(), e),
        }
    }
}
