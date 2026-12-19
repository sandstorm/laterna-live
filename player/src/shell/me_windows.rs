//! What the window side has of each ME: its output window and display, rebuilt when the switcher rebuilds MEs.
//!
//! On the show machine there is the multiview window (one row per ME: PVW left with a green tally, PGM right with a
//! red one, the active ME marked yellow on the left) and, per ME, an output window (O opens / hides it, F makes it
//! fullscreen on the display it is on; show.json `window` or `--fullscreen` / `--output-window` open it at start).
//! The terminal shows the log; Ctrl+C quits. `--headless` runs without windows (outputs: Syphon, DeckLink, --screenshot-dir),
//! the main loop paced at the frame rate (--fps).

use std::sync::Arc;

use laterna_core::FrameRate;
use laterna_core::show::config::MeName;
use laterna_switcher::me::OutSurface;
use laterna_switcher::render::multiview::Multiview;
use winit::monitor::MonitorHandle;
use winit::window::Window;

use super::Shell;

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
    pub(super) name: MeName,
    /// its frame size
    pub(super) size: (i32, i32),
    pub(super) out: Option<OutWin>,
    pub(super) monitor: Option<MonitorHandle>,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) frame_rate: FrameRate,
    /// its output window goes fullscreen (configured, and the display is there)
    pub(super) full: bool,
}

impl Shell {
    pub(super) fn me_window(&self, i: usize) -> Option<&MeWindow> {
        self.running.as_ref().and_then(|r| r.mes.get(i))
    }

    /// MEs the switcher started again with new settings: their name, size and frame rate here, the multiview made
    /// anew on their frames, an output window handed to the new ME.
    pub(super) fn mes_rebuilt(&mut self, which: &[usize]) {
        let Some(r) = self.running.as_mut() else { return };
        let infos = r.switcher.mes();
        for &i in which {
            let (Some(m), Some(b)) = (infos.get(i), r.mes.get_mut(i)) else { continue };
            (b.name, b.size, b.frame_rate) = (m.name.clone(), (m.frames.width, m.frames.height), m.frame_rate);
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
