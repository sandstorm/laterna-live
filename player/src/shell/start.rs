//! Starting: the GL context the MEs share frames with, the switcher, the windows per ME, the multiview and the
//! control surfaces.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use laterna_base_gl::{self as gl, OffscreenGlContext, WindowSurface};
use laterna_core::ports::{NoWindows, Windows};
use laterna_core::show::config::OutputWindow;
use laterna_switcher::render::multiview::Multiview;
use laterna_switcher::switcher::{self, Switcher};
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowLevel};

use super::multiview::Running;
use super::options::Start;
use super::me_windows::MeWindow;
use super::state::WindowChange;
use super::Shell;

impl Shell {
    /// Starts the switcher (its MEs sharing textures with `gl`), the multiview and the control surfaces.
    pub(super) fn start(&mut self, gl: OffscreenGlContext, mv_window: Option<(WindowSurface, Window)>, el: Option<&ActiveEventLoop>) -> Result<(), String> {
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
        let windows: Arc<dyn Windows> = match &self.output_windows.port {
            Some(p) => p.clone(),
            None => Arc::new(NoWindows),
        };
        let ports = switcher::Ports { outputs: self.opts.outputs.clone(), config: self.opts.config.clone(), windows, wizard: self.opts.wizard, log: crate::logger::last, gl: gl.share_group() };
        let switcher = Switcher::start(config, show, ports)?;
        let mut mes = vec![];
        for (i, m) in switcher.mes().iter().enumerate() {
            // a display that is not connected (the show's HDMI output on a laptop alone): a plain window on the main
            // display instead, so the show still starts
            let mut missing = false;
            let monitor = match (m.window, el) {
                (Some(OutputWindow { display: Some(d), .. }), Some(el)) => match el.available_monitors().nth(d.0) {
                    Some(mon) => Some(mon),
                    None => {
                        log::warn!("{}: display {} is not connected: output window on the main display, not fullscreen", m.name, d.0);
                        missing = true;
                        el.primary_monitor().or_else(|| el.available_monitors().next())
                    }
                },
                (_, Some(el)) => el.primary_monitor().or_else(|| el.available_monitors().next()),
                _ => None,
            };
            let full = m.window.is_some_and(|w| w.fullscreen) && !missing;
            if m.window_open && el.is_some() {
                self.output_windows.changes.push(WindowChange { me: i, open: true, fullscreen: full });
            }
            mes.push(MeWindow { name: m.name.clone(), size: (m.frames.width, m.frames.height), out: None, monitor, frame_rate: m.frame_rate, full });
        }
        let multiview = Multiview::new(&gl, switcher.mes().iter().map(|m| m.frames.clone()).collect())?;
        if let Some((_, w)) = &mv_window {
            let (mw, mh) = multiview.size();
            let _ = w.request_inner_size(LogicalSize::new(960.0, 960.0 * mh as f64 / mw as f64));
        }
        let s = surfaces(&switcher);
        self.workers = s.workers;
        self.local_web = s.local_web;
        self.switcher = Some(switcher.handle());
        self.running = Some(Running { switcher, mes, multiview, gl, mv_window });
        self.started = Instant::now();
        crate::restart::started();
        Ok(())
    }

    pub(super) fn open_windows(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let on_top = self.start.as_ref().is_none_or(|s| s.switcher.always_on_top.0);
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
