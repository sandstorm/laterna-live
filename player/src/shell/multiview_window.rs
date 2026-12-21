//! The multiview window: laterna-switcher's `Multiview` drawn at MULTIVIEW_FPS and presented into its window
//! (headless: drawn only for screenshots), tried again every second when it fails, saved as a screenshot on P. The
//! window floats, is fullscreen on a display (whose mode it leaves as it is), or is hidden: a show without a multiview.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use laterna_base_gl::{OffscreenGlContext, WindowSurface};
use laterna_core::api::command::{IdentifyRequest, WindowPlace};
use laterna_core::api::snapshot::Snapshot;
use laterna_core::show::route::Sink;
use laterna_core::show::settings::AlwaysOnTop;
use laterna_core::FrameRate;
use laterna_switcher::render::identify::Identify;
use laterna_switcher::render::multiview::Multiview;
use laterna_switcher::switcher::MeInfo;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Fullscreen, Window, WindowLevel};

use super::output_windows::MultiviewRequest;

/// The multiview's frame rate (the main thread's pace; the outputs run at their MEs').
const MULTIVIEW_FPS: u32 = 60;

/// The window and the surface the multiview is presented into.
struct NativeWindow {
    surface: WindowSurface,
    window: Window,
    /// false: hidden, the show has no multiview
    shown: bool,
}

/// The next frame of the main thread.
pub(super) struct Pace {
    /// when to wake for it
    pub(super) next: Instant,
    /// one is due now and no window's redraw brings it: the multiview's is hidden
    pub(super) due: bool,
}

/// The multiview, its window and its pace.
pub(super) struct MultiviewWindow {
    /// The picture: a row per ME (PVW, PGM, the active ME marked), drawn from the MEs' frames and the snapshot.
    /// Made anew when the switcher rebuilds MEs; its GL objects are deleted by `delete` (GL needs the context).
    multiview: Multiview,
    /// `None` with `--headless`.
    window: Option<NativeWindow>,
    /// Above other windows, while it floats.
    on_top: AlwaysOnTop,
    /// The test image in the window while Setup asks for it.
    identify: Identify,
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
    /// The multiview of the MEs `mes`; `window` sized to its aspect, hidden until `show`.
    pub(super) fn new(gl: &OffscreenGlContext, mes: &[MeInfo], window: Option<(WindowSurface, Window)>, on_top: AlwaysOnTop, screenshots: Option<PathBuf>) -> Result<MultiviewWindow, String> {
        let multiview = Multiview::new(gl, mes.iter().map(|m| m.frames.clone()).collect())?;
        if let Some((_, w)) = &window {
            let (mw, mh) = multiview.size();
            let _ = w.request_inner_size(LogicalSize::new(960.0, 960.0 * mh as f64 / mw as f64));
        }
        let window = window.map(|(surface, window)| NativeWindow { surface, window, shown: false });
        Ok(MultiviewWindow { multiview, window, on_top, identify: Identify::default(), next_frame: Instant::now(), retry_at: None, screenshots, screenshots_saved: 0 })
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
        self.window.as_ref().is_some_and(|w| w.window.id() == window)
    }

    /// Does what the switcher requested of the window.
    pub(super) fn follow(&mut self, request: MultiviewRequest, gl: &OffscreenGlContext, el: &ActiveEventLoop) {
        match request {
            MultiviewRequest::Show { open, place } => self.show(open, place, el),
            MultiviewRequest::Identify(asked) => self.identify(asked, gl),
            MultiviewRequest::AlwaysOnTop(on_top) => {
                self.on_top = on_top;
                self.set_level();
            }
        }
    }

    /// Shows the window at `place` (a display that is not connected: floating), or hides it.
    pub(super) fn show(&mut self, open: bool, place: WindowPlace, el: &ActiveEventLoop) {
        let Some(w) = &mut self.window else { return };
        let monitor = place.display().filter(|_| open).and_then(|display| {
            let monitor = el.available_monitors().nth(display.0);
            if monitor.is_none() {
                log::warn!("multiview: display {} is not connected: a floating window", display.0);
            }
            monitor
        });
        let (is, wanted) = (w.window.fullscreen(), monitor.map(|monitor| Fullscreen::Borderless(Some(monitor))));
        // (to another display too: the window system moves no fullscreen window)
        if is.is_some() && is != wanted {
            w.window.set_fullscreen(None);
        }
        w.window.set_visible(open);
        if wanted.is_some() && is != wanted {
            w.window.set_fullscreen(wanted);
        }
        w.shown = open;
        self.set_level();
    }

    /// Above the other windows if the operator wants that and it floats.
    fn set_level(&self) {
        let Some(w) = &self.window else { return };
        let on_top = self.on_top.0 && w.window.fullscreen().is_none();
        w.window.set_window_level(if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
    }

    /// The window shows the test image for the next moment, as large as the window (None: the multiview again).
    fn identify(&mut self, asked: Option<IdentifyRequest>, gl: &OffscreenGlContext) {
        let Some(w) = self.window.as_ref().filter(|w| w.shown) else { return };
        let size = w.window.inner_size();
        let size = (size.width.max(16) as i32, size.height.max(16) as i32);
        let _turn = gl.turn();
        if let Err(e) = self.identify.set(&gl.gl, asked.into_iter().collect(), size, FrameRate::per_second(MULTIVIEW_FPS)) {
            log::warn!("multiview: test image: {}", e);
        }
    }

    /// Asks the window for a redraw when its next frame is due (`Pace`; `None`: there is no window).
    pub(super) fn pace(&mut self) -> Option<Pace> {
        let w = self.window.as_ref()?;
        let now = Instant::now();
        let due = now >= self.next_frame;
        if due {
            if w.shown {
                w.window.request_redraw();
            }
            let period = Duration::from_secs(1) / MULTIVIEW_FPS;
            self.next_frame += period;
            if self.next_frame < now {
                self.next_frame = now + period;
            }
        }
        Some(Pace { next: self.next_frame, due: due && !w.shown })
    }

    /// Draws the multiview of `s` and shows it, or the test image while it is asked for (`time`: the show clock's);
    /// `screenshot`: then saves the multiview as a screenshot (P). Returns what kept it from being shown (`None`:
    /// shown, hidden, or waiting to try again).
    pub(super) fn draw(&mut self, gl: &OffscreenGlContext, s: &Snapshot, time: f64, screenshot: bool) -> Option<String> {
        if !screenshot && self.window.as_ref().is_some_and(|w| !w.shown) {
            return None;
        }
        let guard = gl.turn();
        self.multiview.draw(gl, s);
        let (mw, mh) = self.multiview.size();
        let mut res = Ok(());
        let shown = self.retry_at.is_none_or(|again| Instant::now() >= again);
        if let Some(w) = self.window.as_ref().filter(|w| w.shown && shown) {
            self.identify.draw(&gl.gl, time, FrameRate::per_second(MULTIVIEW_FPS), gl.fbo);
            let (picture, (pw, ph)) = self.identify.of(&Sink::MultiviewWindow).unwrap_or((self.multiview.fbo(), (mw, mh)));
            let size = w.window.inner_size();
            res = gl.present_from(&w.surface, size.width as i32, size.height as i32, picture, pw, ph, Some(0));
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

    /// Deletes the multiview's GL objects, before the context goes.
    pub(super) fn delete(&mut self, gl: &OffscreenGlContext) {
        let _turn = gl.turn();
        self.identify.clear(&gl.gl);
        self.multiview.delete(&gl.gl);
    }
}
