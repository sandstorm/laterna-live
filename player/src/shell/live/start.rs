//! Starting: the multiview window and the GL context the MEs share frames with, the switcher, the output windows,
//! the control surfaces.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use laterna_base_gl::{self as gl, OffscreenGlContext, WindowSurface};
use laterna_core::api::command::WindowPlace;
use laterna_core::ports::{NoWindows, Windows};
use laterna_switcher::switcher::{self, Switcher};
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowLevel};

use super::Live;
use crate::shell::keyboard::Keyboard;
use crate::shell::multiview_window::MultiviewWindow;
use crate::shell::options::{Options, Start};
use crate::shell::output_windows::{OutputWindowSettings, OutputWindows, OutputWindowsPort};

impl Live {
    /// With windows: the multiview window and a GL context for it, then the show started (`start`).
    pub(in crate::shell) fn start_windowed(start: Start, opts: &Options, el: &ActiveEventLoop) -> Result<Live, String> {
        let on_top = start.switcher.always_on_top.0;
        // (without a multiview the window is there too, hidden: it can be asked for while the show runs)
        let shown = start.switcher.multiview.as_ref().is_some_and(|window| window.open);
        let attrs = Window::default_attributes()
            .with_title("Laterna Live — multiview")
            .with_inner_size(LogicalSize::new(960.0, 540.0))
            .with_visible(shown)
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
        Live::start(start, opts, gl, Some((mv_surface, mv_window)), Some(el))
    }

    /// Starts the switcher (its MEs sharing textures with `gl`), the output windows (`el`: with windows), the
    /// multiview and the control surfaces.
    pub(in crate::shell) fn start(start: Start, opts: &Options, gl: OffscreenGlContext, mv_window: Option<(WindowSurface, Window)>, el: Option<&ActiveEventLoop>) -> Result<Live, String> {
        let Start { switcher: config, show, surfaces } = start;
        crate::display::stay_awake();
        if let Some(n) = crate::restart::note() {
            log::info!("{}", n);
        }
        serialize_gl_if_needed(&gl);
        let groups = show.catalog.groups().len();
        log::info!("show: {} scenes in {} group{}", show.catalog.scenes().len(), groups, if groups == 1 { "" } else { "s" });
        let (port, port_end) = OutputWindowsPort::new();
        let windows: Arc<dyn Windows> = match el {
            Some(_) => port,
            None => Arc::new(NoWindows),
        };
        let (multiview_window, on_top) = (config.multiview.clone(), config.always_on_top);
        let ports = switcher::Ports { outputs: opts.outputs.clone(), config: opts.config.clone(), timelines: Arc::new(laterna_store_folder::FolderTimelines::new()), windows, wizard: opts.wizard, log: crate::logger::last, gl: gl.share_group() };
        let switcher = Switcher::start(config, show, ports)?;
        let mes = switcher.mes();
        let settings = OutputWindowSettings { vsync: opts.vsync, keep_display_mode: opts.keep_display_mode };
        let output_windows = el.map(|el| OutputWindows::new(port_end, &mes, el, settings));
        let mut multiview = MultiviewWindow::new(&gl, &mes, mv_window, on_top, opts.screenshots.clone())?;
        if let (Some(el), Some(window)) = (el, multiview_window) {
            multiview.show(window.open, WindowPlace::of(window.display), el);
        }
        let s = surfaces(&switcher);
        #[cfg(target_os = "macos")]
        if let (Some(address), true) = (&s.web_ui, output_windows.is_some()) {
            crate::menu::add_open_ui(address.clone());
        }
        crate::restart::started();
        Ok(Live { workers: s.workers, switcher, output_windows, multiview, gl, keyboard: Keyboard::default(), web_ui: s.web_ui, started_at: Instant::now() })
    }
}

/// ANGLE on its OpenGL backend breaks with contexts used from several threads at once: take turns there
/// (LATERNA_GL_SERIAL=1 / 0 forces it on / off).
fn serialize_gl_if_needed(gl: &OffscreenGlContext) {
    let renderer = gl.gl.string(gl::RENDERER);
    log::info!("renderer: {}", renderer);
    let serial = match std::env::var("LATERNA_GL_SERIAL").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => renderer.contains("ANGLE") && renderer.contains("OpenGL"),
    };
    gl::SERIALIZE.store(serial, Ordering::Relaxed);
    if serial {
        log::info!("renderer: the MEs take turns on the GPU (ANGLE on OpenGL)");
    }
}
