//! The multiview window: laterna-switcher's `Multiview` drawn at MULTIVIEW_FPS and presented into its window
//! (headless: drawn only for screenshots), tried again every second when it fails, saved as a screenshot on P.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use laterna_base_gl::{OffscreenGlContext, WindowSurface};
use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::settings::AlwaysOnTop;
use laterna_switcher::render::multiview::Multiview;
use laterna_switcher::switcher::MeInfo;
use winit::dpi::LogicalSize;
use winit::window::{Window, WindowLevel};

/// The multiview's frame rate (the main thread's pace; the outputs run at their MEs').
const MULTIVIEW_FPS: f64 = 60.0;

/// The multiview, its window and its pace.
pub(super) struct MultiviewWindow {
    /// The picture: a row per ME (PVW, PGM, the active ME marked), drawn from the MEs' frames and the snapshot.
    /// Made anew when the switcher rebuilds MEs; its GL objects are deleted by `delete` (GL needs the context).
    multiview: Multiview,
    /// The window and the surface it is presented into. `None` with `--headless`.
    window: Option<(WindowSurface, Window)>,
    /// When to draw the next frame. It is drawn at MULTIVIEW_FPS on its own timer, not in step with the display:
    /// waiting for the display would hold ANGLE's lock and stall the MEs.
    next_frame: Instant,
    /// Showing a frame failed; try again at this moment. The MEs go on meanwhile. `None`: it is shown.
    retry_at: Option<Instant>,
    /// Where P saves screenshots (`--screenshots`); `None`: P only says so.
    screenshots: Option<PathBuf>,
    /// How many screenshots were saved so far; numbers the next file.
    screenshots_saved: usize,
}

impl MultiviewWindow {
    /// The multiview of the MEs `mes`; `window` sized to its aspect.
    pub(super) fn new(gl: &OffscreenGlContext, mes: &[MeInfo], window: Option<(WindowSurface, Window)>, screenshots: Option<PathBuf>) -> Result<MultiviewWindow, String> {
        let multiview = Multiview::new(gl, mes.iter().map(|m| m.frames.clone()).collect())?;
        if let Some((_, w)) = &window {
            let (mw, mh) = multiview.size();
            let _ = w.request_inner_size(LogicalSize::new(960.0, 960.0 * mh as f64 / mw as f64));
        }
        Ok(MultiviewWindow { multiview, window, next_frame: Instant::now(), retry_at: None, screenshots, screenshots_saved: 0 })
    }

    /// The MEs were rebuilt (now `mes`): the multiview made anew on their frames.
    pub(super) fn rebuilt(&mut self, gl: &OffscreenGlContext, mes: &[MeInfo]) {
        match Multiview::new(gl, mes.iter().map(|m| m.frames.clone()).collect()) {
            Ok(mv) => {
                let mut old = std::mem::replace(&mut self.multiview, mv);
                let _turn = gl.turn();
                old.delete(&gl.gl);
            }
            Err(e) => log::warn!("multiview: {}", e),
        }
    }

    /// Whether `window` is the multiview window.
    pub(super) fn is(&self, window: winit::window::WindowId) -> bool {
        self.window.as_ref().is_some_and(|(_, w)| w.id() == window)
    }

    /// Above other windows, or not.
    pub(super) fn set_on_top(&self, AlwaysOnTop(on): AlwaysOnTop) {
        if let Some((_, w)) = &self.window {
            w.set_window_level(if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
        }
    }

    /// Asks the window for a redraw when its next frame is due. Returns when to wake for the frame after (`None`:
    /// there is no window).
    pub(super) fn pace(&mut self) -> Option<Instant> {
        let (_, w) = self.window.as_ref()?;
        let now = Instant::now();
        if now >= self.next_frame {
            w.request_redraw();
            let period = Duration::from_secs_f64(1.0 / MULTIVIEW_FPS);
            self.next_frame += period;
            if self.next_frame < now {
                self.next_frame = now + period;
            }
        }
        Some(self.next_frame)
    }

    /// Draws the multiview of `s` and shows it; `screenshot`: then saves it as a screenshot (P). Returns what kept
    /// it from being shown (`None`: shown, or waiting to try again).
    pub(super) fn draw(&mut self, gl: &OffscreenGlContext, s: &Snapshot, screenshot: bool) -> Option<String> {
        let guard = gl.turn();
        self.multiview.draw(gl, s);
        let (mw, mh) = self.multiview.size();
        let mut res = Ok(());
        let shown = self.retry_at.is_none_or(|again| Instant::now() >= again);
        if let Some((surface, window)) = self.window.as_ref().filter(|_| shown) {
            let size = window.inner_size();
            res = gl.present_from(surface, size.width as i32, size.height as i32, self.multiview.fbo(), mw, mh, Some(0));
            if res.is_err() {
                gl.make_current_surfaceless();
            }
        }
        let png = screenshot.then(|| self.multiview.read_rgba(gl));
        self.multiview.done(&gl.gl);
        drop(guard);
        if let Some(px) = png {
            self.save_screenshot(mw as u32, mh as u32, &px);
        }
        // the multiview shows the show, it is not the show: the MEs go on, its window is tried again every second
        match res {
            Ok(()) => {
                if shown && self.retry_at.take().is_some() {
                    log::info!("multiview: back");
                }
                None
            }
            Err(e) => {
                if self.retry_at.is_none() {
                    log::warn!("multiview: {} (the MEs go on)", e);
                }
                self.retry_at = Some(Instant::now() + Duration::from_secs(1));
                Some(format!("multiview: {}", e))
            }
        }
    }

    fn save_screenshot(&mut self, w: u32, h: u32, rgba: &[u8]) {
        let Some(dir) = &self.screenshots else { return log::info!("screenshot: no --screenshots <dir>") };
        let _ = std::fs::create_dir_all(dir);
        self.screenshots_saved += 1;
        let file = dir.join(format!("screenshot_{}.png", self.screenshots_saved));
        match std::fs::write(&file, laterna_base_media::png::encode_rgba(w, h, rgba)) {
            Ok(()) => log::info!("screenshot: {}", file.display()),
            Err(e) => log::warn!("{}: {}", file.display(), e),
        }
    }

    /// Deletes the multiview's GL objects (`gl` current); before the context goes.
    pub(super) fn delete(&mut self, gl: &OffscreenGlContext) {
        let _turn = gl.turn();
        self.multiview.delete(&gl.gl);
    }
}
