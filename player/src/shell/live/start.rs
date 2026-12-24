//! Starting: the GL context everything shares, the switcher, its windows, the controllers.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use laterna_base_gl::{self as gl, OffscreenGlContext};
use laterna_core::ports::{NoWindows, Windows};
use laterna_core::show::settings::WindowMode;
use laterna_switcher::{switcher, Switcher};
use winit::event_loop::ActiveEventLoop;

use super::Live;
use crate::shell::keyboard::Keyboard;
use crate::shell::options::{Options, Start};
use crate::shell::output_windows::{OutputWindows, OutputWindowsPort, WindowSettings};
use crate::shell::screenshots::Screenshots;

impl Live {
    /// With windows: a GL context that can draw into them, then the show started (`start`).
    pub(in crate::shell) fn start_windowed(start: Start, opts: &Options, el: &ActiveEventLoop) -> Result<Live, String> {
        Live::start(start, opts, OffscreenGlContext::for_windows(16, 16, crate::window::native_display(el)?)?)
    }

    /// Starts the switcher (its threads share textures with `gl`), its windows (they open in the first `follow`) and the
    /// controllers.
    pub(in crate::shell) fn start(start: Start, opts: &Options, gl: OffscreenGlContext) -> Result<Live, String> {
        let Start { switcher: config, catalog, store, sources, controllers } = start;
        crate::display::stay_awake();
        if let Some(n) = crate::process::restart::note() {
            log::info!("{}", n);
        }
        serialize_gl_if_needed(&gl);
        let groups = catalog.groups().len();
        log::info!("show: {} scenes in {} group{}", catalog.scenes().len(), groups, if groups == 1 { "" } else { "s" });
        let settings = WindowSettings { vsync: opts.vsync, keep_display_mode: opts.keep_display_mode };
        let (port, port_end) = OutputWindowsPort::new();
        let (windows, output_windows): (Arc<dyn Windows>, _) = match opts.window_mode {
            WindowMode::Windows => (port, Some(OutputWindows::new(port_end, settings))),
            WindowMode::Headless => (Arc::new(NoWindows), None),
        };
        let ports = switcher::Ports { store, sources, outputs: opts.outputs.clone(), config: opts.config.clone(), timelines: Arc::new(laterna_store_folder::FolderTimelines::new()), windows, wizard: opts.wizard, log: crate::process::logger::last, gl: gl.share_group() };
        let switcher = Switcher::start(config, Arc::new(catalog), ports)?;
        let controllers = controllers(&switcher);
        #[cfg(target_os = "macos")]
        if let (Some(address), true) = (&controllers.web_ui, output_windows.is_some()) {
            crate::menu::add_open_ui(address.clone());
        }
        crate::process::restart::started();
        let now = Instant::now();
        Ok(Live { workers: controllers.workers, switcher, output_windows, gl, keyboard: Keyboard::default(), screenshots: Screenshots::new(opts.screenshots.clone()), web_ui: controllers.web_ui, started_at: now, next_round: now })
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
